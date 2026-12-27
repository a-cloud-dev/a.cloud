mod discovery;
mod tokens;
mod tokens_real;

fn now() -> u64 {
    u64::try_from(acloud_base::secret::unix_now()).expect("a time after 1970")
}
