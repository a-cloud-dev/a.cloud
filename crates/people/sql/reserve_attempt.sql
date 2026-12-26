INSERT INTO login_attempts (key, attempts, started)
VALUES ($1, 1, $2)
ON CONFLICT (key) DO UPDATE SET
    attempts = CASE
        WHEN login_attempts.started <= $2 - $3 THEN 1
        ELSE login_attempts.attempts + 1
    END,
    started = CASE
        WHEN login_attempts.started <= $2 - $3 THEN $2
        ELSE login_attempts.started
    END
RETURNING key, attempts
