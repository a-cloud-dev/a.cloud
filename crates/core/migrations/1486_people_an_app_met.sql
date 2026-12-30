CREATE TABLE public.plugin_people (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    person_id bigint NOT NULL REFERENCES public.users (id) ON DELETE CASCADE,
    PRIMARY KEY (plugin_id, tenant, person_id)
);
CREATE INDEX plugin_people_person ON public.plugin_people (person_id);

INSERT INTO public.plugin_people (tenant, plugin_id, person_id)
    SELECT tenant, plugin_id, owner_id FROM public.plugin_resources WHERE owner_id IS NOT NULL
    UNION
    SELECT tenant, plugin_id, user_id FROM public.plugin_resource_shares WHERE user_id IS NOT NULL
    UNION
    SELECT s.tenant, s.plugin_id, m.user_id FROM public.plugin_resource_shares s
        JOIN public.group_members m ON m.group_id = s.group_id;

CREATE TRIGGER only_installed_apps_write BEFORE INSERT ON public.plugin_people
    FOR EACH ROW EXECUTE FUNCTION public.refuse_row_of_absent_plugin();
