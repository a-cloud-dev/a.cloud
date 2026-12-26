SELECT EXISTS (
    SELECT 1 FROM unnest($1::bigint[]) AS asked(id)
    WHERE asked.id IS NOT NULL
      AND NOT EXISTS (SELECT 1 FROM users WHERE users.id = asked.id AND NOT is_disabled)
) OR EXISTS (
    SELECT 1 FROM unnest($2::bigint[]) AS asked(id)
    WHERE asked.id IS NOT NULL
      AND NOT EXISTS (SELECT 1 FROM groups WHERE groups.id = asked.id)
)
