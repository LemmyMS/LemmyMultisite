DROP TRIGGER multi_community_search_document_delete ON multi_community;
DROP TRIGGER person_search_document_delete ON person;
DROP TRIGGER community_search_document_delete ON community;
DROP TRIGGER comment_search_document_delete ON comment;
DROP TRIGGER post_search_document_delete ON post;

DROP FUNCTION search_document_delete_trigger();

DROP INDEX idx_search_document_tsv;
DROP INDEX idx_search_document_title_tsv;

DROP TABLE search_document;

DROP TYPE search_object_type;

ALTER TYPE post_sort_type_enum RENAME TO post_sort_type_enum_old;
CREATE TYPE post_sort_type_enum AS ENUM (
    'Active', 'Hot', 'New', 'Old', 'Top', 'MostComments', 'NewComments', 'Controversial', 'Scaled'
);
ALTER TABLE local_site ALTER COLUMN default_post_sort_type TYPE post_sort_type_enum
    USING (CASE WHEN default_post_sort_type::text = 'Relevance' THEN 'Hot'
                ELSE default_post_sort_type::text END)::post_sort_type_enum;
ALTER TABLE local_user ALTER COLUMN default_post_sort_type TYPE post_sort_type_enum
    USING (CASE WHEN default_post_sort_type::text = 'Relevance' THEN 'Hot'
                ELSE default_post_sort_type::text END)::post_sort_type_enum;
DROP TYPE post_sort_type_enum_old;

ALTER TYPE comment_sort_type_enum RENAME TO comment_sort_type_enum_old;
CREATE TYPE comment_sort_type_enum AS ENUM ('Hot', 'Top', 'New', 'Old', 'Controversial');
ALTER TABLE local_site ALTER COLUMN default_comment_sort_type TYPE comment_sort_type_enum
    USING (CASE WHEN default_comment_sort_type::text = 'Relevance' THEN 'Hot'
                ELSE default_comment_sort_type::text END)::comment_sort_type_enum;
ALTER TABLE local_user ALTER COLUMN default_comment_sort_type TYPE comment_sort_type_enum
    USING (CASE WHEN default_comment_sort_type::text = 'Relevance' THEN 'Hot'
                ELSE default_comment_sort_type::text END)::comment_sort_type_enum;
DROP TYPE comment_sort_type_enum_old;
