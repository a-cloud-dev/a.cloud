CREATE TABLE public.app_pools (
    name text NOT NULL PRIMARY KEY CHECK (name ~ '^[a-z0-9]([a-z0-9-]{0,46}[a-z0-9])?$'),
    servers integer NOT NULL CHECK (servers BETWEEN 1 AND 100),
    made_at bigint NOT NULL
);

CREATE TABLE public.app_places (
    plugin_id text NOT NULL PRIMARY KEY REFERENCES public.plugins (id) ON DELETE CASCADE,
    pool text NOT NULL REFERENCES public.app_pools (name) ON DELETE CASCADE
);

CREATE INDEX app_places_of_pool ON public.app_places (pool);

CREATE TABLE public.app_pool_management (
    pool text NOT NULL PRIMARY KEY REFERENCES public.app_pools (name) ON DELETE CASCADE,
    manager_id text NOT NULL REFERENCES public.app_managers (id),
    set_name text NOT NULL CHECK (set_name ~ '^[a-z0-9]([a-z0-9-]{0,46}[a-z0-9])?$'),
    since bigint NOT NULL
);

CREATE TABLE public.app_pool_management_ended (
    pool text NOT NULL,
    manager_id text NOT NULL REFERENCES public.app_managers (id),
    ended_at bigint NOT NULL,
    allowed_at bigint,
    PRIMARY KEY (pool, manager_id)
);
