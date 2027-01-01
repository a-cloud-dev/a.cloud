UPDATE accounts_leaving SET due_at = 0
WHERE account IN (SELECT account FROM accounts_leaving WHERE account = $1 FOR UPDATE SKIP LOCKED)
