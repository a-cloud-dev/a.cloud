CREATE FUNCTION public.plugin_work_forget_event(of_scope text, listener text, sender text, event text)
    RETURNS void LANGUAGE sql SET search_path = pg_catalog, public, pg_temp AS $$
    DELETE FROM public.plugin_work
    WHERE scope = of_scope AND plugin_id = listener AND kind = 'event'
      AND payload ->> 'source' = sender AND name = event
$$;

REVOKE ALL ON FUNCTION public.plugin_work_forget_event(text, text, text, text) FROM PUBLIC;
