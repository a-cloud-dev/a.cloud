use std::io::Write;
use std::sync::{Arc, Mutex};

use tracing::Dispatch;
use tracing::subscriber::{DefaultGuard, NoSubscriber};
use tracing_subscriber::filter::LevelFilter;

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let mut held = self.0.lock().expect("logs");
        held.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub struct Logs {
    lines: Lines,
    _listening: DefaultGuard,
    _second_so_that_no_other_test_decides_for_the_first: Dispatch,
}

impl Logs {
    pub fn keep() -> Self {
        let lines = Lines::default();
        let writer = lines.clone();
        let seen = tracing_subscriber::fmt()
            .with_max_level(LevelFilter::DEBUG)
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        Self {
            lines,
            _listening: tracing::subscriber::set_default(seen),
            _second_so_that_no_other_test_decides_for_the_first: Dispatch::new(NoSubscriber::new()),
        }
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.lines.0.lock().expect("logs")).into_owned()
    }
}
