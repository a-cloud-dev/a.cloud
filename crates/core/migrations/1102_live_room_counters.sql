ALTER TABLE plugin_live_documents
    ADD COLUMN log_ops bigint NOT NULL DEFAULT 0,
    ADD COLUMN log_bytes bigint NOT NULL DEFAULT 0,
    ADD COLUMN op_bytes bigint NOT NULL DEFAULT 0;

WITH held AS (
    SELECT o.tenant, o.plugin_id, o.kind, o.resource_id,
        count(*) FILTER (WHERE o.seq > d.snapshot_version) AS log_ops,
        coalesce(sum(octet_length(o.data)) FILTER (WHERE o.seq > d.snapshot_version), 0) AS log_bytes,
        sum(octet_length(o.data)) AS op_bytes
    FROM plugin_live_ops o JOIN plugin_live_documents d USING (tenant, plugin_id, kind, resource_id)
    GROUP BY 1, 2, 3, 4
)
UPDATE plugin_live_documents d
SET log_ops = held.log_ops, log_bytes = held.log_bytes, op_bytes = held.op_bytes
FROM held
WHERE (d.tenant, d.plugin_id, d.kind, d.resource_id)
    = (held.tenant, held.plugin_id, held.kind, held.resource_id);

CREATE FUNCTION tell_plugin_room_rights() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_notify('acloud_plugin_room_rights', 'changed');
    RETURN NULL;
END $$;

DO $$
DECLARE
    found text;
BEGIN
    FOREACH found IN ARRAY ARRAY[
        'group_members', 'iam_rules', 'plugin_file_grants', 'plugin_resource_shares',
        'plugin_resources', 'shares', 'team_folders', 'team_folder_groups'
    ]
    LOOP
        EXECUTE format(
            'CREATE TRIGGER tells_plugin_room_rights AFTER INSERT OR UPDATE OR DELETE OR TRUNCATE ON %I
             FOR EACH STATEMENT EXECUTE FUNCTION tell_plugin_room_rights()',
            found);
    END LOOP;
END $$;

CREATE TRIGGER moves_tell_plugin_room_rights
    AFTER UPDATE OF parent_id, trashed_at, owner_id OR DELETE ON nodes
    FOR EACH STATEMENT EXECUTE FUNCTION tell_plugin_room_rights();

CREATE TRIGGER account_changes_tell_plugin_room_rights
    AFTER UPDATE OF is_admin, is_disabled, deleted_at OR DELETE ON users
    FOR EACH STATEMENT EXECUTE FUNCTION tell_plugin_room_rights();
