SELECT id, username, display_name, email, email_confirmed, is_admin, is_disabled, quota_bytes, created_at, start_page FROM users WHERE email_confirmed AND lower(email) = lower($1) AND NOT is_disabled
