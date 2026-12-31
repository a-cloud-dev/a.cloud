ALTER TABLE public.cloud_servers ADD COLUMN pool text NOT NULL DEFAULT '';

CREATE UNLOGGED TABLE public.pool_signs (
    pool text NOT NULL,
    work text NOT NULL CHECK (work IN ('apps', 'letters', 'search', 'storage')),
    seen_at bigint NOT NULL,
    PRIMARY KEY (pool, work)
);
