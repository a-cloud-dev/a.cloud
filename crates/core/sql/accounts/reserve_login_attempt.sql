INSERT INTO login_attempts (key, attempts, started)
VALUES (
    $1 || '|' || COALESCE(
        (
            SELECT id::text
            FROM users
            WHERE lower(username) = lower($2) OR (email_confirmed AND lower(email) = lower($2))
            ORDER BY lower(username) = lower($2) DESC
            LIMIT 1
        ),
        'x:' || lower($2)
    ),
    1,
    $3
)
ON CONFLICT (key) DO UPDATE SET
    attempts = CASE
        WHEN login_attempts.started <= $3 - $4 THEN 1
        ELSE login_attempts.attempts + 1
    END,
    started = CASE
        WHEN login_attempts.started <= $3 - $4 THEN $3
        ELSE login_attempts.started
    END
RETURNING key, attempts
