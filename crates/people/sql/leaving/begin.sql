INSERT INTO accounts_leaving (account, begun_at, begun_by, begun_by_name, to_user, to_team, entries)
SELECT $1, $2, $3, coalesce((SELECT username FROM users WHERE id = $3), ''), $4, $5,
    coalesce((SELECT nodes FROM file_counts WHERE owner_id = $1), 0)
ON CONFLICT (account) DO NOTHING
