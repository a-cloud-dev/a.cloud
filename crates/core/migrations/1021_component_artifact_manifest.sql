-- Existing preview artifacts have no digest-bound policy. Never derive it from
-- the mutable plugin listing; they must not authorize newly declared actions.
ALTER TABLE plugin_component_artifacts
    ADD COLUMN manifest_json jsonb
    CHECK (jsonb_typeof(manifest_json) = 'object');
