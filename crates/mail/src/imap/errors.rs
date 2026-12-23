use acloud_core::Error;

use super::response::Reply;

pub fn core_reply(error: &Error) -> Reply {
    match error {
        Error::NotFound => Reply::no_code("NONEXISTENT", "no such mailbox or message"),
        Error::AlreadyExists(_) => Reply::no_code("ALREADYEXISTS", "mailbox already exists"),
        Error::QuotaExceeded => Reply::no_code("OVERQUOTA", "quota exceeded"),
        Error::Forbidden => Reply::no_code("NOPERM", "permission denied"),
        Error::Unauthorized => Reply::no_code("AUTHENTICATIONFAILED", "authentication failed"),
        Error::Busy => Reply::no_code("UNAVAILABLE", "the server is busy, try again shortly"),
        Error::Throttled => Reply::no_code("UNAVAILABLE", "too many attempts, try again later"),
        Error::Changed | Error::Locked => {
            Reply::no_code("CONTACTADMIN", "the mailbox changed, try again")
        }
        Error::Invalid { reason, .. } => Reply::no_code("CANNOT", reason),
        other => {
            tracing::error!(error = %other, "imap command failed");
            Reply::no_code("SERVERBUG", "internal error")
        }
    }
}
