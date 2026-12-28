CREATE TABLE public.ended_sign_ins (
    token_hash bytea PRIMARY KEY CHECK (octet_length(token_hash) = 32),
    user_id bigint NOT NULL,
    ended_at bigint NOT NULL,
    is_by_the_person boolean NOT NULL
);

CREATE FUNCTION public.remember_ended_sign_in() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    INSERT INTO ended_sign_ins (token_hash, user_id, ended_at, is_by_the_person)
    VALUES (OLD.token_hash, OLD.user_id, extract(epoch FROM now())::bigint, false)
    ON CONFLICT (token_hash) DO NOTHING;
    RETURN NULL;
END
$$;

CREATE TRIGGER login_sessions_remembered AFTER DELETE ON public.login_sessions
    FOR EACH ROW EXECUTE FUNCTION public.remember_ended_sign_in();
