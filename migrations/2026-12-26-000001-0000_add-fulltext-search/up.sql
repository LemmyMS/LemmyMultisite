CREATE TYPE search_object_type AS enum (
    'Post',
    'Comment',
    'Community',
    'Person',
    'MultiCommunity'
);

ALTER TYPE post_sort_type_enum ADD VALUE 'Relevance';
ALTER TYPE comment_sort_type_enum ADD VALUE 'Relevance';

CREATE TABLE search_document (
    object_type search_object_type NOT NULL,
    object_id int NOT NULL,
    language_id int,
    title_tokens text NOT NULL DEFAULT '',
    body_tokens text NOT NULL DEFAULT '',
    tokenizer_version int NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (object_type, object_id)
);

CREATE INDEX idx_search_document_tsv ON search_document USING gin (
    (setweight(to_tsvector('simple'::regconfig, title_tokens), 'A') ||
     setweight(to_tsvector('simple'::regconfig, body_tokens), 'B'))
);

CREATE INDEX idx_search_document_title_tsv ON search_document USING gin (
    to_tsvector('simple'::regconfig, title_tokens)
);

CREATE FUNCTION search_document_delete_trigger() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM search_document
    WHERE object_type = TG_ARGV[0]::search_object_type
      AND object_id = OLD.id;
    RETURN OLD;
END;
$$;

CREATE TRIGGER post_search_document_delete AFTER DELETE ON post
    FOR EACH ROW EXECUTE FUNCTION search_document_delete_trigger('Post');
CREATE TRIGGER comment_search_document_delete AFTER DELETE ON comment
    FOR EACH ROW EXECUTE FUNCTION search_document_delete_trigger('Comment');
CREATE TRIGGER community_search_document_delete AFTER DELETE ON community
    FOR EACH ROW EXECUTE FUNCTION search_document_delete_trigger('Community');
CREATE TRIGGER person_search_document_delete AFTER DELETE ON person
    FOR EACH ROW EXECUTE FUNCTION search_document_delete_trigger('Person');
CREATE TRIGGER multi_community_search_document_delete AFTER DELETE ON multi_community
    FOR EACH ROW EXECUTE FUNCTION search_document_delete_trigger('MultiCommunity');
