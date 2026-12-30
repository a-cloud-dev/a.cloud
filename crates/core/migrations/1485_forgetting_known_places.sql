ALTER TABLE public.account_places ADD COLUMN forgotten boolean DEFAULT false NOT NULL;

CREATE FUNCTION public.forget_the_networks_of_a_revoked_app_password() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    DELETE FROM account_places WHERE user_id = OLD.user_id AND kind = 'app-network';
    RETURN NULL;
END
$$;

CREATE TRIGGER app_tokens_forget_networks AFTER DELETE ON public.app_tokens
    FOR EACH ROW EXECUTE FUNCTION public.forget_the_networks_of_a_revoked_app_password();
