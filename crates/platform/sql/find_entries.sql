WITH asked AS (
    SELECT websearch_to_tsquery('search_german', $4)
            || websearch_to_tsquery('search_english', $4) AS words,
        to_tsquery('search_simple', $5) AS prefix
), mine AS (
    SELECT e.id, e.entry_id, e.about, d.id AS doc, d.title, d.path, e.changed_at, d.title_tsv
    FROM plugin_search_entries e
    JOIN search_doc d ON d.kind = 9 AND d.ref_id = e.id
    WHERE e.tenant = $1 AND e.plugin_id = $2 AND e.id = ANY($3)
        AND ($6::jsonb IS NULL OR e.about @> $6)
        AND ($10::text IS NULL OR NOT search_doc_has(d.id, d.title, $10))
), matched AS (
    SELECT m.doc, 1 AS in_title, 0::real AS rank
    FROM mine m, asked a
    WHERE m.title_tsv @@ a.prefix AND ($9 = '' OR search_name_has(m.title, $9))
    UNION ALL
    SELECT c.doc_id, 0, ts_rank_cd(c.tsv, a.words)
    FROM search_chunk c, asked a
    WHERE c.tsv @@ a.words AND c.doc_id IN (SELECT doc FROM mine)
), best AS (
    SELECT doc, max(in_title) AS in_title, max(rank) AS rank FROM matched GROUP BY doc
    ORDER BY 2 DESC, 3 DESC, doc DESC
    LIMIT $7 OFFSET $8
)
SELECT m.id, m.entry_id, m.about, m.title, m.path, m.changed_at, shown.snippet
FROM best b
JOIN mine m USING (doc)
CROSS JOIN LATERAL (
    SELECT ts_headline(
            CASE c.lang WHEN 'german' THEN 'search_german'::regconfig
                WHEN 'english' THEN 'search_english'::regconfig
                ELSE 'search_simple'::regconfig END,
            c.body, a.words, 'StartSel="", StopSel="", MaxWords=28, MinWords=10, MaxFragments=1'
        ) AS snippet
    FROM search_chunk c, asked a
    WHERE c.doc_id = b.doc
    ORDER BY c.tsv @@ a.words DESC, ts_rank_cd(c.tsv, a.words) DESC, c.id
    LIMIT 1
) shown
ORDER BY b.in_title DESC, b.rank DESC, m.changed_at DESC, m.entry_id
