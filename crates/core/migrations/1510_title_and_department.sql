ALTER TABLE public.users
    ADD COLUMN title text NOT NULL DEFAULT ''
        CONSTRAINT users_title_is_one_line
        CHECK (char_length(title) <= 100 AND title !~ '[\u0001-\u001f\u007f-\u009f\u2028\u2029]'),
    ADD COLUMN department text NOT NULL DEFAULT ''
        CONSTRAINT users_department_is_one_line
        CHECK (char_length(department) <= 100 AND department !~ '[\u0001-\u001f\u007f-\u009f\u2028\u2029]'),
    ADD COLUMN title_from bigint REFERENCES public.oidc_providers (id) ON DELETE SET NULL,
    ADD COLUMN department_from bigint REFERENCES public.oidc_providers (id) ON DELETE SET NULL;

ALTER TABLE public.oidc_providers
    ADD COLUMN claim_title text,
    ADD COLUMN claim_department text;
