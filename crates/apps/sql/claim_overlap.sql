SELECT plugin_id, value FROM plugin_claims
WHERE plugin_id <> $1 AND kind = $2
    AND (value = $3
        OR (kind = 'path' AND (starts_with(value, $3 || '/') OR starts_with($3, value || '/'))))
LIMIT 1
