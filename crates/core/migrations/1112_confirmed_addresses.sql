ALTER TABLE users ADD COLUMN email_confirmed BOOLEAN NOT NULL DEFAULT FALSE;

UPDATE users u SET email_confirmed = TRUE
WHERE u.email IS NOT NULL
  AND (
    EXISTS (SELECT FROM identities i WHERE i.user_id = u.id AND lower(i.email) = lower(u.email))
    OR EXISTS (
      SELECT FROM user_invitations v
      WHERE v.used_at IS NOT NULL AND lower(v.email) = lower(u.email)
        AND u.created_at BETWEEN v.used_at AND v.used_at + 60
    )
  );

DROP INDEX users_email;
CREATE UNIQUE INDEX users_email ON users (lower(email)) WHERE email_confirmed;
