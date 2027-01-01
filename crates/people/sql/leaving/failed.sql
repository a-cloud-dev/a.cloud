UPDATE accounts_leaving
SET failures = failures + 1, due_at = $2 + least(600, 5 * (2 ^ least(failures, 10))::bigint)
WHERE account = $1
