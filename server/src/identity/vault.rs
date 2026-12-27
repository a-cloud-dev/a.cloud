use laravel::crypt;

pub fn seal(plain: &str) -> laravel::Result<String> {
    crypt::encrypt_string(plain)
}

pub fn open(sealed: &str) -> laravel::Result<String> {
    crypt::decrypt_string(sealed)
}

pub fn opened(sealed: &str) -> Option<String> {
    open(sealed).ok()
}
