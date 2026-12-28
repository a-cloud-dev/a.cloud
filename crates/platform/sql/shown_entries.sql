WITH asked AS (
    SELECT websearch_to_tsquery('search_german', $2)
        || websearch_to_tsquery('search_english', $2) AS words
)
SELECT e.id, e.entry_id, e.about, d.title, d.path, e.changed_at,
    coalesce(shown.snippet, '') AS snippet
FROM plugin_search_entries e
JOIN search_doc d ON d.kind = 9 AND d.ref_id = e.id
LEFT JOIN LATERAL (
    SELECT ts_headline(
            CASE c.lang WHEN 'german' THEN 'search_german'::regconfig
                WHEN 'english' THEN 'search_english'::regconfig
                ELSE 'search_simple'::regconfig END,
            c.body, a.words, 'StartSel="", StopSel="", MaxWords=28, MinWords=10, MaxFragments=1'
        ) AS snippet
    FROM search_chunk c, asked a
    WHERE c.doc_id = d.id
    ORDER BY c.tsv @@ a.words DESC, ts_rank_cd(c.tsv, a.words) DESC, c.id
    LIMIT 1
) shown ON TRUE
WHERE e.id = ANY($1)
ORDER BY e.changed_at DESC, e.id DESC
