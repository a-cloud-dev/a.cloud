#[cfg(unix)]
mod job;
#[cfg(unix)]
mod sandbox;
#[cfg(unix)]
mod worker;

#[cfg(unix)]
#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    if let Some(tool) = std::env::args().nth(1) {
        return sandbox::execute(&tool);
    }
    worker::serve().await
}

#[cfg(not(unix))]
fn main() -> std::io::Result<()> {
    Err(std::io::Error::other("The TeX worker requires Linux"))
}
