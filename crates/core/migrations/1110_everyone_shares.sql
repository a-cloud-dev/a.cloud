ALTER TABLE plugin_resource_shares ADD COLUMN everyone boolean NOT NULL DEFAULT false;
ALTER TABLE plugin_resource_shares DROP CONSTRAINT plugin_resource_shares_check;
ALTER TABLE plugin_resource_shares ADD CONSTRAINT plugin_resource_shares_one_grantee
    CHECK (num_nonnulls(user_id, group_id) = CASE WHEN everyone THEN 0 ELSE 1 END);
CREATE INDEX plugin_resource_shares_everyone ON plugin_resource_shares
    (tenant, plugin_id, kind, resource_id) WHERE everyone;
