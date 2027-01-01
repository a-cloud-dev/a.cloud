SELECT NOT EXISTS (
    SELECT FROM nodes n JOIN nodes parent ON parent.id = n.parent_id
    WHERE parent.owner_id = $1 AND parent.is_dir
      AND NOT EXISTS (SELECT FROM team_folders t WHERE t.node_id = n.id))
