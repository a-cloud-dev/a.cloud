CREATE TABLE agent_token_apps (
    token_id BIGINT NOT NULL REFERENCES agent_tokens (id) ON DELETE CASCADE,
    plugin_id TEXT NOT NULL REFERENCES plugins (id) ON DELETE CASCADE,
    may_write BOOLEAN NOT NULL,
    PRIMARY KEY (token_id, plugin_id)
);
