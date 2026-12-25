CREATE TABLE sign_in_steps (
    token_hash bytea PRIMARY KEY,
    kind text NOT NULL,
    user_id bigint REFERENCES users ON DELETE CASCADE,
    content jsonb NOT NULL,
    expires_at bigint NOT NULL
);
CREATE INDEX sign_in_steps_user ON sign_in_steps (user_id);
CREATE INDEX sign_in_steps_expiry ON sign_in_steps (expires_at);

CREATE OR REPLACE FUNCTION end_logins_of(target BIGINT) RETURNS VOID AS $$
BEGIN
    UPDATE users SET remember_token = NULL WHERE id = target AND remember_token IS NOT NULL;
    DELETE FROM login_sessions WHERE user_id = target;
    DELETE FROM sign_in_steps WHERE user_id = target;
END;
$$ LANGUAGE plpgsql;

CREATE OR REPLACE FUNCTION users_end_sessions() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    NEW.remember_token := NULL;
    DELETE FROM login_sessions WHERE user_id = NEW.id;
    DELETE FROM sign_in_steps WHERE user_id = NEW.id;
    RETURN NEW;
END
$$;
