CREATE UNIQUE INDEX plugin_component_grants_port
    ON plugin_component_grants (capability, resource) WHERE capability IN ('inbound', 'inbound-plain');
