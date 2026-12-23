SELECT EXISTS (SELECT 1 FROM dav_objects WHERE collection_id = $1 AND (uid = ANY($2) OR uri = ANY($3)))
