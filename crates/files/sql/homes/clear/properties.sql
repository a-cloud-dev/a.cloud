DELETE FROM node_properties WHERE ctid = ANY(ARRAY(
    SELECT ctid FROM node_properties WHERE user_id = $1 LIMIT $2))
