ALTER TABLE public.plugin_work ADD COLUMN claimed_by text;
ALTER TABLE public.outgoing_messages ADD COLUMN claimed_by text;
