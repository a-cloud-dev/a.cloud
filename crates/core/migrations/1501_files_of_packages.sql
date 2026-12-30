CREATE TABLE public.plugin_component_files (
    plugin_id text NOT NULL,
    digest text NOT NULL,
    path text COLLATE "C" NOT NULL CHECK (length(path) BETWEEN 1 AND 200),
    size bigint NOT NULL CHECK (size >= 0),
    blob_hash text NOT NULL CHECK (blob_hash ~ '^[0-9a-f]{64}$'),
    PRIMARY KEY (plugin_id, digest, path),
    FOREIGN KEY (plugin_id, digest)
        REFERENCES public.plugin_component_artifacts (plugin_id, digest) ON DELETE CASCADE
);

CREATE INDEX plugin_component_files_blob ON public.plugin_component_files (blob_hash);

CREATE TRIGGER plugin_component_file_releases_blob AFTER DELETE ON public.plugin_component_files
    FOR EACH ROW EXECUTE FUNCTION public.release_component_blob();
