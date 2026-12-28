use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

const WRITTEN_BY_ANOTHER_PROCESS: &str = r#"cat > "$0" && chmod 700 "$0""#;

pub fn write_program(path: &Path, script: &str) {
    let mut writer = Command::new("/bin/sh")
        .args(["-c", WRITTEN_BY_ANOTHER_PROCESS])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .expect("a shell");
    let mut words = writer.stdin.take().expect("its input");
    words.write_all(script.as_bytes()).expect("the script");
    drop(words);
    assert!(writer.wait().expect("its end").success());
}
