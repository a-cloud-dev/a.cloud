NOT n.is_dir
AND n.trashed_at IS NULL
AND n.mtime BETWEEN $4 AND $5
AND EXISTS (SELECT 1 FROM unnest($6::bigint[], $7::bigint[]) AS s(first, last) WHERE n.mtime BETWEEN s.first AND s.last)
AND (cardinality($8::text[]) = 0 OR lower(n.mime) LIKE ANY ($8::text[]))
AND (NOT $10::boolean OR EXISTS (SELECT 1 FROM stars st WHERE st.user_id = $1 AND st.node_id = n.id))
