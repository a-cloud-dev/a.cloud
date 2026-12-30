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

WITH stretches AS (
    SELECT m.plugin_id, m.digest, min(g.generation) AS first, max(g.created_at) AS last
    FROM public.plugin_component_members m
    JOIN public.plugin_component_generations g USING (scope, generation)
    WHERE m.scope = 'default'
    GROUP BY m.plugin_id, m.digest
),
known AS (
    SELECT a.plugin_id, a.digest, a.version, s.first, coalesce(s.last, 0) AS used_at,
        CASE WHEN a.version ~ '^[0-9]{1,9}\.[0-9]{1,9}\.[0-9]{1,9}([-+]|$)'
             THEN string_to_array(substring(a.version FROM '^[0-9.]+'), '.')::bigint[] END AS place
    FROM public.plugin_component_artifacts a
    LEFT JOIN stretches s USING (plugin_id, digest)
)
INSERT INTO public.plugin_component_versions
    (plugin_id, digest, version, used_at, was_live, came_after)
SELECT k.plugin_id, k.digest, k.version, k.used_at,
    k.first IS NOT NULL OR EXISTS (SELECT 1 FROM known o
        WHERE o.plugin_id = k.plugin_id AND o.first IS NOT NULL AND o.place > k.place),
    coalesce(
    (SELECT m.digest FROM public.plugin_component_members m
     WHERE m.scope = 'default' AND m.plugin_id = k.plugin_id AND m.generation < k.first
     ORDER BY m.generation DESC LIMIT 1),
    (SELECT o.digest FROM known o WHERE o.plugin_id = k.plugin_id AND o.place < k.place
     ORDER BY o.place DESC, o.version DESC LIMIT 1))
FROM known k;
