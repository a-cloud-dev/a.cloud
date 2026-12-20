use crate::{
    sandbox::run,
    worker::{Cache, key},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs,
    io::{self, Read},
    path::Path,
};

#[derive(Deserialize)]
struct Source {
    path: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    engine: String,
    main_file: String,
    files: Vec<Source>,
}

fn safe(path: &str) -> bool {
    let parts = path.split('/');
    path.len() <= 1000
        && parts.clone().count() <= 12
        && parts.into_iter().all(|part| {
            !part.is_empty()
                && part.len() <= 250
                && !part.starts_with(['.', '-'])
                && part
                    .chars()
                    .all(|c| c.is_alphanumeric() || " _-.()".contains(c))
        })
        && matches!(
            Path::new(&path.to_lowercase())
                .extension()
                .and_then(|ext| ext.to_str()),
            Some("tex" | "ltx" | "cls" | "sty" | "txt" | "bib" | "bst" | "def")
        )
}

fn read(path: &Path, max: u64) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    let file = fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("Invalid TeX output"));
    }
    file.take(max + 1).read_to_end(&mut data)?;
    if data.len() as u64 > max {
        return Err(io::Error::other("TeX output limit exceeded"));
    }
    Ok(data)
}

fn logs(dir: &Path) -> io::Result<String> {
    use std::io::{Seek, SeekFrom};
    let mut file = fs::File::open(dir.join("compiler.log"))?;
    let pos = file.metadata()?.len().saturating_sub(65536);
    file.seek(SeekFrom::Start(pos))?;
    let mut bytes = Vec::new();
    file.take(65536).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).replace(dir.to_string_lossy().as_ref(), "."))
}

impl Request {
    pub fn unsupported_path(&self) -> Option<&str> {
        self.files
            .iter()
            .find(|f| !safe(&f.path))
            .map(|f| f.path.as_str())
    }

    pub fn valid(&self) -> bool {
        let mut names = HashSet::new();
        matches!(self.engine.as_str(), "pdflatex" | "xelatex" | "lualatex")
            && self.files.len() <= 128
            && self
                .files
                .iter()
                .all(|f| safe(&f.path) && names.insert(&f.path) && f.text.len() <= 1_048_576)
            && self.files.iter().map(|f| f.text.len()).sum::<usize>() <= 8_388_608
            && names.contains(&self.main_file)
            && matches!(
                self.main_file.to_lowercase().rsplit('.').next(),
                Some("tex" | "ltx")
            )
    }

    async fn pass(&self, dir: &Path) -> io::Result<bool> {
        let mut args = vec![
            "-no-shell-escape",
            "-interaction=nonstopmode",
            "-halt-on-error",
            "-file-line-error",
            "-jobname=acloud",
        ];
        match self.engine.as_str() {
            "xelatex" => args.push("-no-pdf"),
            "lualatex" => args.push("--nosocket"),
            _ => {}
        }
        args.push(&self.main_file);
        run(dir, &self.engine, &args).await
    }

    async fn bibliography(&self, dir: &Path, scope: &str, cache: &mut Cache) -> io::Result<bool> {
        let (tool, control) = if dir.join("acloud.bcf").is_file() {
            ("biber", read(&dir.join("acloud.bcf"), 4_194_304)?)
        } else {
            let aux = read(&dir.join("acloud.aux"), 4_194_304)?;
            let text = String::from_utf8_lossy(&aux);
            if !text.contains("\\bibdata{") {
                return Ok(true);
            }
            ("bibtex", aux)
        };
        let mut inputs = vec![tool.as_bytes(), self.engine.as_bytes(), &control];
        for source in &self.files {
            if !source.path.ends_with(".tex") {
                inputs.extend([source.path.as_bytes(), source.text.as_bytes()]);
            }
        }
        let id = key(scope, &inputs);
        let bbl = dir.join("acloud.bbl");
        if let Some(hit) = cache.get(id) {
            fs::write(bbl, hit)?;
            return Ok(true);
        }
        let args: &[&str] = if tool == "biber" {
            &["--noconf", "acloud"]
        } else {
            &["acloud"]
        };
        if !run(dir, tool, args).await? {
            return Ok(false);
        }
        cache.put(id, read(&bbl, 4_194_304)?);
        Ok(true)
    }

    pub async fn run(self, scope: &str, cache: &mut Cache) -> io::Result<Value> {
        let work = tempfile::tempdir()?;
        let dir = work.path();
        for source in &self.files {
            let path = dir.join(&source.path);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?
            }
            fs::write(path, source.text.as_bytes())?;
        }
        let mut ok = self.pass(dir).await?;
        if ok && dir.join("acloud.aux").exists() {
            ok = self.bibliography(dir, scope, cache).await?;
        }
        if ok {
            ok = self.pass(dir).await?;
        }
        if ok && (dir.join("acloud.bbl").exists() || logs(dir)?.contains("Rerun to get")) {
            ok = self.pass(dir).await?;
        }
        if ok && self.engine == "xelatex" {
            ok = run(dir, "xdvipdfmx", &["-o", "acloud.pdf", "acloud.xdv"]).await?;
        }
        let pdf = if ok && dir.join("acloud.pdf").is_file() {
            let bytes = read(&dir.join("acloud.pdf"), 16_777_216)?;
            bytes.starts_with(b"%PDF-").then(|| STANDARD.encode(bytes))
        } else {
            None
        };
        Ok(json!({"ok":pdf.is_some(),"log":logs(dir)?,"pdfBase64":pdf,"cached":false}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_project_paths() {
        for name in [
            "main.tex",
            "chapter (1).ltx",
            "chapters/a file.tex",
            "styles/article.cls",
            "refs.bib",
        ] {
            assert!(safe(name));
        }
        for name in [
            "tex",
            "../a.tex",
            "/x.tex",
            "./x.tex",
            "-x.tex",
            "x.bcf",
            "job.pdf",
            "foo//x.tex",
            "dir/a|b.tex",
        ] {
            assert!(!safe(name));
        }
    }
}
