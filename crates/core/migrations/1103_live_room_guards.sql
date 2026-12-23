CREATE TABLE plugin_live_guards (
    tenant text NOT NULL,
    plugin_id text NOT NULL,
    kind text NOT NULL,
    resource_id text NOT NULL,
    needs jsonb NOT NULL,
    PRIMARY KEY (tenant, plugin_id, kind, resource_id),
    FOREIGN KEY (tenant, plugin_id, kind, resource_id)
        REFERENCES plugin_resources ON DELETE CASCADE
);

CREATE TRIGGER tells_plugin_room_rights AFTER INSERT OR UPDATE OR DELETE OR TRUNCATE ON plugin_live_guards
    FOR EACH STATEMENT EXECUTE FUNCTION tell_plugin_room_rights();
