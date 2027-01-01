SELECT to_user, to_team, receiver, receiver_is_gone(account) AS is_receiver_gone
FROM accounts_leaving WHERE account = $1
