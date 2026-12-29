use std::net::TcpListener;
use std::ops::Range;
use std::sync::atomic::{AtomicU16, Ordering};

const NEVER_LENT_BY_THE_SYSTEM: Range<u16> = 20_000..32_000;
const FOR_ONE_PROCESS: u16 = 400;

static NEXT: AtomicU16 = AtomicU16::new(0);

fn first_of_this_process() -> u16 {
    let shares = u32::from(
        (NEVER_LENT_BY_THE_SYSTEM.end - NEVER_LENT_BY_THE_SYSTEM.start) / FOR_ONE_PROCESS,
    );
    let share = u16::try_from(std::process::id() % shares).expect("a small number");
    NEVER_LENT_BY_THE_SYSTEM.start + share * FOR_ONE_PROCESS
}

pub fn free_port() -> u16 {
    let first = first_of_this_process();
    loop {
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        assert!(
            next < FOR_ONE_PROCESS,
            "every port of this process is given"
        );
        if TcpListener::bind(("127.0.0.1", first + next)).is_ok() {
            return first + next;
        }
    }
}

pub fn free_ports<const COUNT: usize>() -> [u16; COUNT] {
    [(); COUNT].map(|()| free_port())
}
