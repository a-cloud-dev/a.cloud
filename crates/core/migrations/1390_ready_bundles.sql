ALTER TABLE public.plugin_component_pages
    ADD COLUMN bundle_br bytea CHECK (octet_length(bundle_br) <= 4194304),
    ADD COLUMN bundle_gzip bytea CHECK (octet_length(bundle_gzip) <= 4194304),
    ALTER COLUMN bundle_br SET STORAGE EXTERNAL,
    ALTER COLUMN bundle_gzip SET STORAGE EXTERNAL;
