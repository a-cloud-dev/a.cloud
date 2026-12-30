CREATE FUNCTION public.plugin_forget_file_grants() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
    DELETE FROM public.plugin_file_grants WHERE plugin_id = OLD.id;
    RETURN NULL;
END $$;

CREATE TRIGGER a_removed_app_loses_the_files_it_was_given AFTER DELETE ON public.plugins
    FOR EACH ROW EXECUTE FUNCTION public.plugin_forget_file_grants();

REVOKE ALL ON FUNCTION public.plugin_forget_file_grants() FROM PUBLIC;

DELETE FROM public.plugin_file_grants g
    WHERE NOT EXISTS (SELECT 1 FROM public.plugins p WHERE p.id = g.plugin_id);
