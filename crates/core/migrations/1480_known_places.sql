CREATE TABLE public.account_places (
    user_id bigint NOT NULL REFERENCES public.users (id) ON DELETE CASCADE,
    place bytea NOT NULL,
    kind text NOT NULL,
    seen_at bigint NOT NULL,
    PRIMARY KEY (user_id, place)
);
