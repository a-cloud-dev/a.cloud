ALTER TABLE plugin_search_entries ADD COLUMN changed_at bigint NOT NULL DEFAULT 0;

UPDATE plugin_search_entries e SET changed_at = d.modified_at * 1000000
FROM search_doc d WHERE d.kind = 9 AND d.ref_id = e.id;

ALTER TABLE plugin_search_entries ALTER COLUMN changed_at DROP DEFAULT;

CREATE INDEX plugin_search_entries_newest
    ON plugin_search_entries (tenant, plugin_id, changed_at DESC, id DESC);

CREATE FUNCTION search_name_has(name text, words text) RETURNS boolean
LANGUAGE sql STABLE PARALLEL SAFE AS $$
    SELECT to_tsvector('search_simple', spaced) @@ websearch_to_tsquery('search_simple', words)
        OR to_tsvector('search_german', spaced) @@ websearch_to_tsquery('search_german', words)
        OR to_tsvector('search_english', spaced) @@ websearch_to_tsquery('search_english', words)
    FROM (SELECT regexp_replace(name, '[[:space:][:punct:]]+', ' ', 'g') AS spaced) one
$$;

CREATE FUNCTION search_doc_has(doc bigint, name text, words text) RETURNS boolean
LANGUAGE sql STABLE PARALLEL SAFE AS $$
    SELECT search_name_has(name, words) OR EXISTS (
        SELECT 1 FROM search_chunk c
        WHERE c.doc_id = doc AND c.tsv @@ (websearch_to_tsquery('search_german', words)
            || websearch_to_tsquery('search_english', words)))
$$;
