CREATE TABLE public.cloud_servers (
    name text PRIMARY KEY CHECK (length(name) BETWEEN 1 AND 64),
    version text NOT NULL,
    zone text,
    store text NOT NULL,
    connections integer NOT NULL CHECK (connections >= 0),
    steady_since bigint NOT NULL,
    seen_at bigint NOT NULL
);
