SELECT doc FROM (
    SELECT d.id AS doc FROM search_doc d
    WHERE d.kind = 9 AND d.title_tsv @@ to_tsquery('search_simple', $1)
    UNION ALL
    SELECT c.doc_id FROM search_chunk c
    WHERE c.kind = 9 AND c.tsv @@ (websearch_to_tsquery('search_german', $2)
        || websearch_to_tsquery('search_english', $2))
) AS matched
LIMIT $3
