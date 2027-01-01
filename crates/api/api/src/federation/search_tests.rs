use super::search::search;
use activitypub_federation::config::Data;
use actix_web::web::Query;
use chrono::Utc;
use lemmy_api_utils::{context::LemmyContext, tenant::TenantContext};
use lemmy_db_schema::{
  SearchSortType, SearchType,
  source::{
    community::{Community, CommunityActions, CommunityFollowerForm, CommunityInsertForm},
    local_user::{LocalUser, LocalUserInsertForm},
    post::{Post, PostInsertForm},
    search::SearchDocument,
  },
  test_data::TestData,
  traits::Followable,
};
use lemmy_db_schema_file::enums::{
  CommunityFollowerState, CommunityVisibility, ListingType, PostSortType, SearchObjectType,
};
use lemmy_db_views_local_user::LocalUserView;
use lemmy_db_views_post::impls::PostQuery;
use lemmy_db_views_site::{SiteView, api::Search};
use lemmy_diesel_utils::{search::fulltext_query, traits::Crud};
use lemmy_utils::error::LemmyResult;
use serial_test::serial;

const POST_TITLE: &str = "御坂0x4e21新人报道";

async fn site_context(
  base: &Data<LemmyContext>,
  local_site_id: lemmy_db_schema_file::newtypes::LocalSiteId,
) -> LemmyResult<(Data<LemmyContext>, TenantContext)> {
  let site_view = SiteView::read_by_id(&mut base.pool(), local_site_id).await?;
  let tenant = TenantContext {
    hostname: site_view.local_site.hostname.clone(),
    scheme: site_view.site.ap_id.scheme().to_string(),
    site_view,
  };
  let context = LemmyContext::with_test_tenant(base, local_site_id).await?;
  Ok((context, tenant))
}

#[actix_web::test]
#[serial]
async fn han_title_search_matches_under_relevance_and_new_sorts() -> LemmyResult<()> {
  let base = LemmyContext::init_test_context().await;
  let pool = &mut base.pool();
  let data = TestData::create(pool).await?;
  let community = Community::create(
    pool,
    &CommunityInsertForm {
      local: Some(true),
      visibility: Some(CommunityVisibility::HomeHiddenFollowers),
      origin_local_site_id: Some(data.local_site.id),
      ..CommunityInsertForm::new(
        data.instance.id,
        format!("han_search_{}", Utc::now().timestamp_subsec_nanos()),
        "pubkey".to_string(),
      )
    },
  )
  .await?;
  let user = LocalUser::create(
    pool,
    &LocalUserInsertForm {
      local_site_id: data.local_site.id,
      ..LocalUserInsertForm::test_form(data.person.id)
    },
    vec![],
  )
  .await?;
  CommunityActions::follow(
    pool,
    &CommunityFollowerForm::new(
      community.id,
      data.person.id,
      CommunityFollowerState::Accepted,
    ),
  )
  .await?;
  let viewer = LocalUserView::read(pool, user.id).await?;
  let post = Post::create(
    pool,
    &PostInsertForm::new(POST_TITLE.to_string(), data.person.id, community.id),
  )
  .await?;

  assert_eq!(
    fulltext_query("御坂"),
    Some("('御':AD <-> '坂':AD | '御':B <-> '坂':B)".to_string()),
    "generated tsquery for 御坂"
  );
  let indexed_post = match SearchDocument::read(pool, SearchObjectType::Post, post.id.0).await? {
    Some(indexed_post) => indexed_post,
    None => panic!("isolated post was not indexed"),
  };
  let title_tokens: Vec<&str> = indexed_post.title_tokens.split_whitespace().collect();
  assert!(title_tokens.contains(&"御"), "{title_tokens:?}");
  assert!(title_tokens.contains(&"坂"), "{title_tokens:?}");

  let (context, tenant) = site_context(&base, data.local_site.id).await?;
  for (search_sort, post_sort) in [
    (SearchSortType::Relevance, PostSortType::Relevance),
    (SearchSortType::New, PostSortType::New),
  ] {
    // Keep the search and direct-query futures off the test task stack.
    let response = Box::pin(search(
      Query(Search {
        search_term: "御坂".to_string(),
        type_: Some(SearchType::Posts),
        listing_type: Some(ListingType::All),
        sort: Some(search_sort),
        limit: Some(20),
        ..Default::default()
      }),
      context.clone(),
      Some(viewer.clone()),
      tenant.clone(),
    ))
    .await?
    .0;

    let direct_query = PostQuery {
      search_term: Some("御坂".to_string()),
      local_user: Some(&viewer.local_user),
      listing_type: Some(ListingType::All),
      sort: Some(post_sort),
      ..Default::default()
    };
    let direct =
      Box::pin(direct_query.list(pool, &tenant.site_view.site, &tenant.site_view.local_site))
        .await?;

    assert_eq!(
      response.posts.len(),
      direct.items.len(),
      "API and direct post counts disagree for {search_sort:?}"
    );
    assert!(
      response.posts.iter().any(|view| view.post.id == post.id),
      "search sort {search_sort:?} did not return the isolated post"
    );
  }

  data.delete(pool).await
}
