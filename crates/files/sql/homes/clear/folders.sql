DELETE FROM nodes WHERE id = ANY(ARRAY(
    SELECT d.id FROM nodes d
    WHERE d.owner_id = $1 AND d.is_dir AND d.parent_id IS NOT NULL
      AND NOT EXISTS (SELECT FROM nodes c WHERE c.parent_id = d.id)
      AND NOT EXISTS (SELECT FROM team_folders t WHERE t.node_id = d.id)
    LIMIT $2))
