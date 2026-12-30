CREATE TABLE public.plugin_people (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    person_id bigint NOT NULL REFERENCES public.users (id) ON DELETE CASCADE,
    PRIMARY KEY (plugin_id, tenant, person_id)
);
CREATE INDEX plugin_people_person ON public.plugin_people (person_id);
