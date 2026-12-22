DELETE FROM iam_rules
WHERE scope_kind IN ('space', 'page', 'project', 'call')
   OR EXISTS (
       SELECT 1 FROM unnest(actions) AS named (id)
       WHERE named.id LIKE 'wiki.%' OR named.id LIKE 'projects.%' OR named.id LIKE 'calls.%'
   );

DELETE FROM search_doc WHERE kind IN (2, 3);
DELETE FROM search_outbox WHERE kind IN (2, 3, 20, 21);
DELETE FROM settings WHERE key = 'instance.apps_off';
DELETE FROM notification_preferences WHERE app IN ('wiki', 'projects');
DROP TABLE IF EXISTS calendar_change_items, calendar_changes, chat_file_shares;
