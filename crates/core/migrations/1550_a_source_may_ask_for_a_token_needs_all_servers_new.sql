ALTER TABLE public.plugin_registries
    ADD COLUMN token_sealed text,
    ADD COLUMN token_set_at bigint,
    ADD COLUMN token_set_by bigint REFERENCES public.users (id) ON DELETE SET NULL;
CREATE INDEX plugin_registries_token_set_by ON public.plugin_registries (token_set_by)
    WHERE token_set_by IS NOT NULL;
