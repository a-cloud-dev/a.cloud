SELECT person.id, CASE WHEN owns(person.id, n.id, n.owner_id) THEN 31 ELSE share_bits(person.id, n.id, $2) END AS bits
FROM users person
JOIN nodes n ON n.id = $3
WHERE person.id = ANY($1) AND NOT person.is_disabled
ORDER BY person.id
