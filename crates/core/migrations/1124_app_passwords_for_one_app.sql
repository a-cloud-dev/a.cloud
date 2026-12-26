ALTER TABLE app_tokens ADD COLUMN plugin_id TEXT REFERENCES plugins (id) ON DELETE CASCADE;

CREATE INDEX app_tokens_plugin ON app_tokens (plugin_id) WHERE plugin_id IS NOT NULL;

CREATE UNIQUE INDEX notices_app_password ON notices (user_id, message)
    WHERE kind = 'app_password_needed' AND read_at IS NULL;
