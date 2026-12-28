WITH asked AS (
    SELECT websearch_to_tsquery('search_german', $4)
            || websearch_to_tsquery('search_english', $4) AS words,
        to_tsquery('search_simple', $5) AS beginnings
)
SELECT e.id, e.entry_id,
    (d.title_tsv @@ a.beginnings AND ($6 = '' OR search_name_has(d.title, $6))
        OR EXISTS (SELECT 1 FROM search_chunk c WHERE c.doc_id = d.id AND c.tsv @@ a.words))
    AND ($7::text IS NULL OR NOT search_doc_has(d.id, d.title, $7)) AS is_matching
FROM asked a, plugin_search_entries e
JOIN search_doc d ON d.kind = 9 AND d.ref_id = e.id
WHERE e.tenant = $1 AND e.plugin_id = $2 AND e.entry_id = ANY($3)
    AND NOT EXISTS (
        SELECT 1 FROM plugin_work w
        WHERE w.tenant = $1 AND w.plugin_id = $2 AND w.kind = 'search' AND w.job_key = e.entry_id
    )
