CREATE TABLE public.plugin_kind_grants (
    tenant text NOT NULL,
    plugin_id text NOT NULL REFERENCES public.plugins (id) ON DELETE CASCADE,
    person_id bigint NOT NULL REFERENCES public.users (id) ON DELETE CASCADE,
    kinds text[] NOT NULL,
    with_shared boolean NOT NULL DEFAULT false,
    given_at bigint,
    refused_at bigint,
    PRIMARY KEY (tenant, plugin_id, person_id),
    CHECK (num_nonnulls(given_at, refused_at) = 1)
);

CREATE INDEX plugin_kind_grants_person ON public.plugin_kind_grants (person_id);

CREATE INDEX plugin_kind_grants_plugin ON public.plugin_kind_grants (plugin_id);

CREATE INDEX nodes_owner_files ON public.nodes USING btree (owner_id, id)
    WHERE ((NOT is_dir) AND (trashed_at IS NULL));

CREATE FUNCTION public.mime_of_kinds(mime text, kinds text[]) RETURNS boolean
    LANGUAGE sql IMMUTABLE PARALLEL SAFE
    AS $$ SELECT mime = ANY (kinds) OR split_part(mime, '/', 1) || '/*' = ANY (kinds) $$;

CREATE FUNCTION public.kinds_declared_by(app text) RETURNS text[]
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$
    SELECT coalesce(array_agg(DISTINCT kind.name), '{}')
    FROM public.plugin_component_live_members m
    CROSS JOIN LATERAL jsonb_array_elements(
        coalesce(m.manifest_json -> 'reads_all', '[]'::jsonb)) AS section(value)
    CROSS JOIN LATERAL jsonb_array_elements_text(section.value -> 'kinds') AS kind(name)
    WHERE m.plugin_id = app
$$;

CREATE FUNCTION public.kinds_permitted_to(app text) RETURNS text[]
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$
    SELECT coalesce(array_agg(kind.name), '{}')
    FROM unnest(public.kinds_declared_by(app)) AS kind(name)
    WHERE EXISTS (
        SELECT 1 FROM public.plugin_component_live_members m
        JOIN public.plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
        WHERE m.plugin_id = app AND g.capability = 'read-all' AND g.resource = kind.name)
    AND EXISTS (
        SELECT 1 FROM public.plugin_component_live_members m
        JOIN public.plugin_component_grants g ON (g.scope, g.plugin_id) = (m.scope, m.plugin_id)
        WHERE m.plugin_id = app AND g.capability = 'acloud:platform/files' AND g.resource = '')
$$;
