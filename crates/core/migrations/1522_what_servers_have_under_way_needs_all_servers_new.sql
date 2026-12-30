CREATE UNLOGGED TABLE public.assistant_confirmations (
    token text PRIMARY KEY,
    user_id bigint NOT NULL REFERENCES public.users (id) ON DELETE CASCADE,
    tool text NOT NULL,
    app text NOT NULL,
    arguments jsonb NOT NULL,
    created_at bigint NOT NULL
);

CREATE INDEX assistant_confirmations_of_a_person
    ON public.assistant_confirmations (user_id, created_at);

CREATE UNLOGGED TABLE public.app_installations (
    app text PRIMARY KEY,
    name text NOT NULL,
    actor bigint NOT NULL,
    request bytea NOT NULL,
    server text NOT NULL,
    outcome jsonb,
    is_told boolean NOT NULL DEFAULT false,
    changed_at bigint NOT NULL
);
