CREATE TABLE public.plugin_set_runs (
    manager_id text NOT NULL REFERENCES public.app_managers (id),
    set_name text NOT NULL CHECK (set_name ~ '^[a-z0-9]([a-z0-9-]{0,46}[a-z0-9])?$'),
    attempt bigint GENERATED ALWAYS AS IDENTITY,
    server text NOT NULL,
    brought jsonb NOT NULL,
    begun_at bigint NOT NULL,
    stays text[],
    PRIMARY KEY (manager_id, set_name)
);
