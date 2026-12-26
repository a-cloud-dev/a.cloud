pub mod app_password;
pub mod autocomplete;
pub mod avatar;
pub mod capabilities;
pub mod groupfolders;
pub mod login_flow;
pub mod notifications;
pub mod preview;
pub mod sharees;
pub mod shares;
pub mod status;
pub mod unified_search;
pub mod user;
pub mod webfinger;

fn segments(path: &str) -> Vec<String> {
    path.split('/')
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}
