CASE WHEN n.owner_id = $1 THEN 31 ELSE share_bits($1, n.id, $2) END
