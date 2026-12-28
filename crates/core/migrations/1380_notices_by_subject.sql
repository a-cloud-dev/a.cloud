CREATE INDEX suite_notifications_about ON public.suite_notifications
    USING gin (plugin_about jsonb_path_ops) WHERE plugin_tenant IS NOT NULL;
