CREATE TABLE public.plugin_management (
    plugin_id text NOT NULL PRIMARY KEY REFERENCES public.plugins (id) ON DELETE CASCADE,
    manager_id text NOT NULL REFERENCES public.app_managers (id),
    set_name text NOT NULL CHECK (set_name ~ '^[a-z0-9]([a-z0-9-]{0,46}[a-z0-9])?$'),
    since bigint NOT NULL
);

CREATE TABLE public.plugin_stops (
    plugin_id text NOT NULL PRIMARY KEY,
    stopped_at bigint NOT NULL,
    stopped_by bigint REFERENCES public.users (id) ON DELETE SET NULL,
    what text NOT NULL,
    why text NOT NULL CHECK (char_length(why) BETWEEN 1 AND 300)
);

CREATE INDEX plugin_management_of_manager ON public.plugin_management (manager_id, set_name);

CREATE TABLE public.plugin_source_management (
    source_id text NOT NULL PRIMARY KEY REFERENCES public.plugin_registries (id) ON DELETE CASCADE,
    manager_id text NOT NULL REFERENCES public.app_managers (id),
    set_name text NOT NULL CHECK (set_name ~ '^[a-z0-9]([a-z0-9-]{0,46}[a-z0-9])?$'),
    since bigint NOT NULL
);

CREATE TABLE public.plugin_management_ended (
    plugin_id text NOT NULL,
    manager_id text NOT NULL REFERENCES public.app_managers (id),
    ended_at bigint NOT NULL,
    allowed_at bigint,
    PRIMARY KEY (plugin_id, manager_id)
);

CREATE TABLE public.plugin_source_management_ended (
    source_id text NOT NULL,
    manager_id text NOT NULL REFERENCES public.app_managers (id),
    ended_at bigint NOT NULL,
    allowed_at bigint,
    PRIMARY KEY (source_id, manager_id)
);

CREATE TABLE public.plugin_distrusted (
    authority text NOT NULL PRIMARY KEY,
    decided_at bigint NOT NULL,
    decided_by bigint REFERENCES public.users (id) ON DELETE SET NULL
);

INSERT INTO public.plugin_distrusted (authority, decided_at)
SELECT id, extract(epoch FROM now())::bigint FROM public.plugin_component_authorities
WHERE NOT trusted;
