#[macro_export]
macro_rules! person_named {
    ($text:literal) => {
        concat!(
            "(SELECT id FROM users WHERE (email_confirmed AND lower(email) = lower(",
            $text,
            ")) OR lower(username) = lower(",
            $text,
            ") ORDER BY (email_confirmed AND lower(email) = lower(",
            $text,
            ")) DESC NULLS LAST LIMIT 1)"
        )
    };
}
