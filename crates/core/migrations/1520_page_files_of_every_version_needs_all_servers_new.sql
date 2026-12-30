CREATE UNLOGGED TABLE public.page_files (
    name text PRIMARY KEY CHECK (length(name) BETWEEN 1 AND 200),
    content bytea NOT NULL,
    seen_at bigint NOT NULL
);
