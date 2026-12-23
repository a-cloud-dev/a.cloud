WITH given AS (
    SELECT *
    FROM unnest($2::text[], $3::text[], $4::text[], $5::text[], $6::text[], $7::bigint[], $8::bigint[],
                $9::boolean[], $10::text[], $11::text[], $12::text[], $13::text[])
        WITH ORDINALITY AS g (uri, uid, etag, data, component, first_start, last_end, is_recurring,
                              search_text, class, title, categories, position)
), counter AS (
    UPDATE dav_collections SET sync_seq = sync_seq + cardinality($2::text[])
    WHERE id = $1
    RETURNING sync_seq - cardinality($2::text[]) AS before
), added AS (
    INSERT INTO dav_objects
        (collection_id, uri, uid, etag, data, size, component, first_start, last_end, is_recurring,
         search_text, created_at, modified_at, class, title, categories)
    SELECT $1, uri, uid, etag, data, octet_length(data), component, first_start, last_end, is_recurring,
           search_text, $14, $14, class, title, ARRAY(SELECT jsonb_array_elements_text(categories::jsonb))
    FROM given
    ORDER BY position
)
INSERT INTO dav_changes (collection_id, seq, uri, is_deleted, changed_at, uid)
SELECT $1, counter.before + given.position, given.uri, false, $14, given.uid
FROM given, counter
