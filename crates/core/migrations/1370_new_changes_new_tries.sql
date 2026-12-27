CREATE OR REPLACE FUNCTION public.search_touch(k smallint, r bigint, o smallint, l smallint, delay integer) RETURNS void
    LANGUAGE sql
    AS $$
    INSERT INTO search_outbox (kind, ref_id, op, lane, run_after, created_at)
    VALUES (k, r, o, l, extract(epoch FROM clock_timestamp())::BIGINT + delay,
            extract(epoch FROM clock_timestamp())::BIGINT)
    ON CONFLICT (kind, ref_id, lane) WHERE claimed_by IS NULL DO UPDATE SET
        op = CASE WHEN search_outbox.op = 2 OR EXCLUDED.op = 2 THEN 2
                  ELSE greatest(search_outbox.op, EXCLUDED.op) END,
        run_after = least(search_outbox.run_after, EXCLUDED.run_after),
        attempts = 0,
        last_error = NULL
$$;
