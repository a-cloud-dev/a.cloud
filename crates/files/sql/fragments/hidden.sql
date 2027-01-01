n.parent_id IN (SELECT w.id FROM waiting_folders($1) w)
