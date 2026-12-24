DROP TABLE dav_changes, dav_shares, dav_objects, dav_collections;
DROP FUNCTION public.search_dav_object_changed(), public.plugin_work_collection_changed();

DELETE FROM iam_rules WHERE scope_kind = 'collection'
    OR EXISTS (SELECT 1 FROM unnest(actions) AS action WHERE starts_with(action, 'collections.'));
DELETE FROM search_doc WHERE kind = 7;
DELETE FROM search_outbox WHERE kind = 7;
DELETE FROM plugin_work WHERE name = 'collection.changed' AND plugin_id = 'platform';
DELETE FROM plugin_component_subscriptions WHERE source = 'platform' AND name = 'collection.changed';
DELETE FROM plugin_component_grants WHERE capability = 'acloud:platform/collections';
DELETE FROM notification_preferences WHERE app = 'contacts';
UPDATE exposure_policies SET target_id = 'people' WHERE target_kind = 'app' AND target_id = 'contacts';
