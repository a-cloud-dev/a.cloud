use rand::Rng;
use totp_rs::{Builder, Secret, Totp};

use super::qr;

const SECRET_BYTES: usize = 20;
const CODE_DIGITS: usize = 6;

pub struct Enrollment {
    pub secret: String,
    pub otpauth_url: String,
    pub qr_data_uri: String,
}

#[derive(Debug, thiserror::Error)]
pub enum TotpFailure {
    #[error("the authenticator secret is not valid")]
    Secret,
    #[error("the authenticator could not be set up")]
    Setup,
}

pub fn new_secret() -> String {
    let bytes: [u8; SECRET_BYTES] = rand::rng().random();
    Secret::from(bytes).to_base32()
}

pub fn totp(secret_base32: &str, issuer: &str, account: &str) -> Result<Totp, TotpFailure> {
    let secret = Secret::try_from_base32(secret_base32).map_err(|_| TotpFailure::Secret)?;
    Builder::new()
        .with_secret(secret)
        .with_issuer(Some(issuer.replace(':', " ")))
        .with_account_name(account.replace(':', " "))
        .build()
        .map_err(|_| TotpFailure::Setup)
}

pub fn enrollment(
    secret_base32: &str,
    issuer: &str,
    account: &str,
) -> Result<Enrollment, TotpFailure> {
    let url = totp(secret_base32, issuer, account)?
        .to_url()
        .map_err(|_| TotpFailure::Setup)?;
    let qr_data_uri = qr::data_uri(&url).ok_or(TotpFailure::Setup)?;

    Ok(Enrollment {
        secret: secret_base32.to_owned(),
        otpauth_url: url,
        qr_data_uri,
    })
}

pub fn digits_of(code: &str) -> Option<String> {
    let digits: String = code
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    (digits.len() == CODE_DIGITS && digits.bytes().all(|b| b.is_ascii_digit())).then_some(digits)
}

pub fn matching_step(totp: &Totp, code: &str, now: u64) -> Option<i64> {
    let digits = digits_of(code)?;
    totp.check(&digits, now)
        .and_then(|step| i64::try_from(step).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_700_000_000;

    #[test]
    fn a_code_is_accepted_for_its_own_step_and_one_step_either_side_only() {
        let secret = new_secret();
        let totp = totp(&secret, "a.cloud", "alice").expect("totp");
        let step = i64::try_from(NOW / 30).expect("step");
        let code = totp.generate(NOW).to_string();

        assert_eq!(matching_step(&totp, &code, NOW), Some(step));
        assert_eq!(matching_step(&totp, &code, NOW + 30), Some(step));
        assert_eq!(matching_step(&totp, &code, NOW + 90), None);
        assert_eq!(
            matching_step(&totp, "000000", NOW).is_some(),
            code == "000000"
        );
        assert_eq!(matching_step(&totp, "12345", NOW), None);
        assert_eq!(matching_step(&totp, "abcdef", NOW), None);
    }

    #[test]
    fn the_enrollment_is_rendered_locally_as_an_inline_image() {
        let secret = new_secret();
        let enrollment = enrollment(&secret, "a.cloud", "alice").expect("enrollment");

        assert!(enrollment.otpauth_url.starts_with("otpauth://totp/"));
        assert!(enrollment.otpauth_url.contains(&secret));
        assert!(
            enrollment
                .qr_data_uri
                .starts_with("data:image/svg+xml;base64,")
        );
    }
}
