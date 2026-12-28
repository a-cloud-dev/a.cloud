WITH asked AS MATERIALIZED (
    SELECT to_tsquery('search_simple', $8) AS beginnings,
        websearch_to_tsquery('search_german', $9)
            || websearch_to_tsquery('search_english', $9) AS words
), walked AS (
    (SELECT e.id, e.changed_at, e.about FROM plugin_search_entries e
    WHERE $13::bigint[] IS NULL
        AND e.tenant = $1 AND e.plugin_id = $2 AND (e.changed_at, e.id) < ($6, $7)
    ORDER BY e.changed_at DESC, e.id DESC
    LIMIT $14)
    UNION ALL
    SELECT e.id, e.changed_at, e.about FROM search_doc d
    JOIN plugin_search_entries e ON e.id = d.ref_id
    WHERE d.id = ANY($13) AND d.kind = 9
        AND e.tenant = $1 AND e.plugin_id = $2 AND (e.changed_at, e.id) < ($6, $7)
)
(SELECT e.id, e.changed_at, TRUE AS is_hit FROM walked e
WHERE ($10::jsonb IS NULL OR e.about @> $10)
    AND NOT EXISTS (
        SELECT 1 FROM jsonb_array_elements(e.about) AS one
        WHERE NOT EXISTS (
            SELECT 1 FROM plugin_resources r
            WHERE r.tenant = $1 AND r.plugin_id = $2
                AND r.kind = one ->> 'kind' AND r.resource_id = one ->> 'id'
                AND (r.owner_id = $3 OR r.plugin_id = ANY($4) OR r.number = ANY($5))
            UNION ALL
            SELECT 1 FROM plugin_resource_shares s
            WHERE s.tenant = $1 AND s.plugin_id = $2
                AND s.kind = one ->> 'kind' AND s.resource_id = one ->> 'id'
                AND (s.everyone OR s.user_id = $3
                    OR s.group_id IN (SELECT group_id FROM group_members WHERE user_id = $3))
        )
    )
    AND EXISTS (
        SELECT 1 FROM search_doc d, asked a
        WHERE d.kind = 9 AND d.ref_id = e.id
            AND (d.title_tsv @@ a.beginnings AND ($11 = '' OR search_name_has(d.title, $11))
                OR EXISTS (SELECT 1 FROM search_chunk c WHERE c.doc_id = d.id AND c.tsv @@ a.words))
            AND ($12::text IS NULL OR NOT search_doc_has(d.id, d.title, $12))
    )
ORDER BY e.changed_at DESC, e.id DESC
LIMIT $15)
UNION ALL
(SELECT e.id, e.changed_at, FALSE FROM plugin_search_entries e
WHERE $13::bigint[] IS NULL
    AND e.tenant = $1 AND e.plugin_id = $2 AND (e.changed_at, e.id) < ($6, $7)
ORDER BY e.changed_at DESC, e.id DESC
OFFSET $14 - 1 LIMIT 1)
