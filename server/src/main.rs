use std::process::ExitCode;

const NOFILE_TARGET: u64 = 65_536;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    if app::needs_no_server(std::env::args().skip(1)) {
        return app::configure_without_a_server().run();
    }
    let _ = rlimit::increase_nofile_limit(NOFILE_TARGET);
    app::configure().run()
}
