COALESCE((SELECT h.id FROM users h WHERE h.id = s.handed_by), s.sharer_id)
