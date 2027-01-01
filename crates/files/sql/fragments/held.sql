CASE WHEN owns($1, n.id, n.owner_id) THEN 31 ELSE share_bits($1, n.id, $2) END
