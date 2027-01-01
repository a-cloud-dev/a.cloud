UPDATE accounts_leaving
SET to_user = $2, to_team = $3, earlier = coalesce(earlier, receiver), receiver = $4,
    folder = CASE WHEN $4::bigint IS NOT NULL THEN folder END, failures = 0, due_at = 0
WHERE account = $1
