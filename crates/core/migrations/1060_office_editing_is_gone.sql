DROP TABLE IF EXISTS editing_locks, editing_presence, editing_ops, editing_docs;
DROP SEQUENCE IF EXISTS editing_presence_rev;

DELETE FROM iam_rules
WHERE actions <@ ARRAY['office.doc.view', 'office.doc.comment', 'office.doc.edit'];

UPDATE iam_rules
SET actions = array_remove(array_remove(array_remove(actions,
    'office.doc.view'), 'office.doc.comment'), 'office.doc.edit')
WHERE actions && ARRAY['office.doc.view', 'office.doc.comment', 'office.doc.edit'];

DELETE FROM exposure_policies WHERE target_kind = 'app' AND target_id = 'office';
