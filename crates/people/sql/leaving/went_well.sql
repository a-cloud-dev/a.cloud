UPDATE accounts_leaving
SET failures = greatest(failures - 1, 0), failed_in_a_row = 0, failing_since = NULL
WHERE account = $1 AND (failures > 0 OR failed_in_a_row > 0)
