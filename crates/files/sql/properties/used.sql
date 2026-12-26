SELECT
    count(*) FILTER (WHERE node_id = $2),
    COALESCE(sum(32 + octet_length(namespace) + octet_length(name) + octet_length(value)), 0)::bigint
FROM node_properties
WHERE user_id = $1
