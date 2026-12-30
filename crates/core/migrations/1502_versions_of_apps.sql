CREATE TABLE public.plugin_component_versions (
    plugin_id text NOT NULL REFERENCES public.plugins (id) ON DELETE CASCADE,
    digest text NOT NULL CHECK (digest ~ '^[0-9a-f]{64}$'),
    version text NOT NULL CHECK (length(version) BETWEEN 1 AND 32),
    used_at bigint NOT NULL,
    was_live boolean NOT NULL DEFAULT false,
    came_after text,
    PRIMARY KEY (plugin_id, digest),
    UNIQUE (plugin_id, version)
);

WITH live AS (
    SELECT DISTINCT ON (m.plugin_id, m.digest) m.plugin_id, m.digest, m.scope, m.generation
    FROM public.plugin_component_members m
    JOIN public.plugin_component_scopes s
        ON s.scope = m.scope AND s.active_generation = m.generation
    ORDER BY m.plugin_id, m.digest, m.scope
)
INSERT INTO public.plugin_component_versions
    (plugin_id, digest, version, used_at, was_live, came_after)
SELECT a.plugin_id, a.digest, a.version, 0, l.digest IS NOT NULL,
    (SELECT m.digest FROM public.plugin_component_members m
     WHERE m.scope = l.scope AND m.plugin_id = l.plugin_id
       AND m.generation < l.generation AND m.digest <> l.digest
     ORDER BY m.generation DESC LIMIT 1)
FROM public.plugin_component_artifacts a LEFT JOIN live l USING (plugin_id, digest);
