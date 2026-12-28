WITH gone AS (
    DELETE FROM login_sessions
    WHERE user_id = $1
      AND ($2::bigint IS NULL OR id = $2)
      AND ($3::bigint IS NULL OR id <> $3)
      AND ($4::bytea IS NULL OR token_hash = $4)
    RETURNING token_hash, user_id, provider_id, id_token_sealed
), told AS (
    INSERT INTO ended_sign_ins (token_hash, user_id, ended_at, is_by_the_person)
    SELECT token_hash, user_id, $5, true FROM gone WHERE $6
    ON CONFLICT (token_hash) DO NOTHING
)
SELECT provider_id, id_token_sealed FROM gone
