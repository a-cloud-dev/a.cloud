use std::fmt::Display;

use acloud_api::AiFault;
use reqwest::StatusCode;

pub(crate) fn logged(fault: AiFault, service: &str, raw: impl Display) -> AiFault {
    tracing::warn!(service, ?fault, %raw, "the provider of the model was asked in vain");
    fault
}

pub(crate) fn of_answer(status: StatusCode) -> AiFault {
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => AiFault::KeyRefused,
        StatusCode::NOT_FOUND => AiFault::ModelUnknown,
        StatusCode::TOO_MANY_REQUESTS => AiFault::TooMany,
        _ => AiFault::ProviderFailed,
    }
}
