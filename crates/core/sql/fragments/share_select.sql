SELECT
    s.id, s.node_id, s.sharer_id, s.permissions, s.expires_at, s.created_at,
    s.token,
    s.password IS NOT NULL AS has_password,
    u.id AS u_id,
    u.username AS u_username,
    u.display_name AS u_display_name,
    CASE WHEN u.email_confirmed THEN u.email END AS u_email,
    u.is_admin AS u_is_admin,
    u.is_disabled AS u_is_disabled,
    u.quota_bytes AS u_quota_bytes,
    u.created_at AS u_created_at,
    g.id AS g_id,
    g.name AS g_name,
    (SELECT count(*) FROM group_members m WHERE m.group_id = g.id) AS g_member_count
FROM shares s
JOIN nodes n ON n.id = s.node_id
LEFT JOIN users u ON u.id = s.user_id
LEFT JOIN groups g ON g.id = s.group_id
