UPDATE accounts_leaving
SET failures = failures + 1, failed_in_a_row = failed_in_a_row + 1,
    failing_since = coalesce(failing_since, $2), due_at = $2 + least(600, 5 * (2 ^ least(failures, 10))::bigint)
WHERE account = $1
