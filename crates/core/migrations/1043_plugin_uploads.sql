ALTER TABLE plugin_blobs ADD COLUMN uploaded_by bigint REFERENCES users(id) ON DELETE CASCADE;
CREATE INDEX plugin_blobs_uploaded_by ON plugin_blobs (uploaded_by, plugin_id) WHERE NOT is_kept;
