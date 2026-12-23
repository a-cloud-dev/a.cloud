CREATE UNIQUE INDEX plugin_component_grants_port
    ON plugin_component_grants (resource) WHERE capability = 'inbound';
