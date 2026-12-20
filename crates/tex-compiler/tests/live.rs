#![cfg(target_os = "linux")]

use acloud_tex_compiler::submit;
use serde_json::{Value, json};
use std::{
    io,
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;

struct Service {
    child: Child,
    socket: PathBuf,
    _directory: TempDir,
}

impl Service {
    fn start() -> io::Result<Self> {
        let directory = tempfile::tempdir()?;
        let socket = directory.path().join("compiler.sock");
        let child = Command::new(env!("CARGO_BIN_EXE_acloud-tex-compiler"))
            .env("TEX_COMPILER_SOCKET", &socket)
            .spawn()?;
        let mut service = Self {
            child,
            socket,
            _directory: directory,
        };
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if UnixStream::connect(&service.socket).is_ok() {
                return Ok(service);
            }
            assert!(service.child.try_wait()?.is_none(), "compiler exited");
            assert!(
                Instant::now() < deadline,
                "compiler socket did not become ready"
            );
            thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn request(engine: &str, files: &[(&str, &str)]) -> Value {
    json!({
        "engine": engine,
        "mainFile": "main.tex",
        "files": files.iter().map(|(path, text)| json!({"path": path, "text": text})).collect::<Vec<_>>()
    })
}

async fn compile(socket: &Path, request: Value) -> io::Result<Value> {
    submit(socket, "live-tests".to_owned(), request).await
}

fn assert_pdf(result: &Value) {
    assert_eq!(result["ok"], true, "{result}");
    assert!(
        result["pdfBase64"]
            .as_str()
            .is_some_and(|pdf| pdf.starts_with("JVBERi0")),
        "expected PDF signature"
    );
}

#[tokio::test]
#[ignore = "requires Linux Landlock and installed TeX engines"]
async fn live_compilation() -> io::Result<()> {
    let service = Service::start()?;
    let main = r"\documentclass{article}\begin{document}\input{chapters/intro}\end{document}";
    let files = [
        ("main.tex", main),
        ("chapters/intro.tex", "A nested document."),
    ];
    for engine in ["pdflatex", "xelatex", "lualatex"] {
        let input = request(engine, &files);
        let first = compile(&service.socket, input.clone()).await?;
        assert_pdf(&first);
        assert_eq!(first["cached"], false);
        let second = compile(&service.socket, input).await?;
        assert_pdf(&second);
        assert_eq!(second["cached"], true);
        assert!(first["pdfBase64"] == second["pdfBase64"]);
    }

    let invalid = request(
        "pdflatex",
        &[("main.tex", main), ("../escape.tex", "escape")],
    );
    let result = compile(&service.socket, invalid).await?;
    assert_eq!(result["ok"], false, "traversal was accepted");

    let forbidden = request(
        "pdflatex",
        &[(
            "main.tex",
            r"\documentclass{article}\begin{document}\input{/etc/passwd}\end{document}",
        )],
    );
    let result = compile(&service.socket, forbidden).await?;
    assert_ne!(result["ok"], true, "forbidden file read succeeded");
    assert!(result["pdfBase64"].is_null());

    let bib = "@book{example, author={Ada Example}, title={A Book}, year={2020}}";
    let bibtex = r"\documentclass{article}\begin{document}\cite{example}\bibliographystyle{plain}\bibliography{refs}\end{document}";
    let biber = r"\documentclass{article}\usepackage[backend=biber]{biblatex}\addbibresource{refs.bib}\begin{document}\cite{example}\printbibliography\end{document}";
    for (main, tool) in [(bibtex, "This is BibTeX"), (biber, "This is Biber")] {
        let result = compile(
            &service.socket,
            request("pdflatex", &[("main.tex", main), ("refs.bib", bib)]),
        )
        .await?;
        assert_pdf(&result);
        assert!(
            result["log"].as_str().is_some_and(|log| log.contains(tool)),
            "{tool} did not run"
        );
    }
    Ok(())
}
