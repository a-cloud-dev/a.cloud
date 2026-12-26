CREATE FUNCTION plugin_outgoing(manifest jsonb)
RETURNS TABLE (capability text, resource text, name text, host text, port integer)
LANGUAGE sql IMMUTABLE PARALLEL SAFE SET search_path = pg_catalog, pg_temp AS $$
    SELECT CASE h WHEN 'any' THEN 'outbound-any' ELSE 'outbound' END,
           CASE h WHEN 'any' THEN p ELSE h || ':' || p END,
           c.key, h, p::integer
    FROM jsonb_each(COALESCE(manifest -> 'connects', '{}')) c
    CROSS JOIN LATERAL jsonb_array_elements_text(c.value -> 'ports') p
    CROSS JOIN LATERAL jsonb_array_elements_text(
        CASE jsonb_typeof(c.value -> 'hosts') WHEN 'array' THEN c.value -> 'hosts'
             ELSE jsonb_build_array(c.value -> 'hosts') END) h
    UNION ALL
    SELECT 'lookups', '', '', '', 0
    WHERE manifest ? 'lookups'
$$;
