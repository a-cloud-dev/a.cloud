CREATE UNLOGGED TABLE public.part_signs (
    plugin_id text NOT NULL PRIMARY KEY REFERENCES public.plugins (id) ON DELETE CASCADE,
    seen_at bigint NOT NULL
);
