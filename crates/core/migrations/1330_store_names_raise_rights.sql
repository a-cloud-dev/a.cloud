CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR DELETE OR UPDATE ON public.plugin_sql_schemas DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.plugin_sql_schemas FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE CONSTRAINT TRIGGER raises_plugin_rights AFTER INSERT OR DELETE OR UPDATE ON public.plugin_component_publishers DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION public.raise_plugin_rights_revision();

CREATE TRIGGER truncate_raises_plugin_rights AFTER TRUNCATE ON public.plugin_component_publishers FOR EACH STATEMENT EXECUTE FUNCTION public.raise_plugin_rights_revision();
