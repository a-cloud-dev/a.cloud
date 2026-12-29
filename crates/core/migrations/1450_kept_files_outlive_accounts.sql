CREATE FUNCTION public.kept_files_belong_to_the_app() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    NEW.uploaded_by := NULL;
    RETURN NEW;
END
$$;

CREATE TRIGGER plugin_blobs_kept BEFORE INSERT OR UPDATE ON public.plugin_blobs
    FOR EACH ROW WHEN (NEW.is_kept AND NEW.uploaded_by IS NOT NULL)
    EXECUTE FUNCTION public.kept_files_belong_to_the_app();

UPDATE public.plugin_blobs SET uploaded_by = NULL WHERE is_kept AND uploaded_by IS NOT NULL;
