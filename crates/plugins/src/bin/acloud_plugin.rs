mod dev;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use acloud_plugins::sdk::{
    build_signed_registry_index, generate_keypair_hex, init_plugin_dir, pack_plugin_dir,
    parse_signing_key,
};
use acloud_plugins::{PackageSignature, verify_and_extract};

fn out_line(msg: &str) {
    let _ = writeln!(io::stdout(), "{msg}");
}

fn err_line(msg: &str) {
    let _ = writeln!(io::stderr(), "{msg}");
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            err_line(&format!("error: {message}"));
            ExitCode::FAILURE
        }
    }
}

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|pair| pair[0] == name)
        .map(|pair| pair[1].as_str())
}

fn run(args: &[String]) -> Result<(), String> {
    let Some(cmd) = args.first().map(String::as_str) else {
        out_line("usage: acloud-plugin <init|dev|keygen|build|verify|publish> [options]");
        return Ok(());
    };
    let rest = &args[1..];
    match cmd {
        "init" => cmd_init(rest),
        "dev" => dev::run(rest),
        "keygen" => cmd_keygen(rest),
        "build" => cmd_build(rest),
        "verify" => cmd_verify(rest),
        "publish" => cmd_publish(rest),
        other => Err(format!("unknown subcommand `{other}`")),
    }
}

fn cmd_init(args: &[String]) -> Result<(), String> {
    let dir = args.first().ok_or("missing target directory")?;
    let id = flag(args, "--id").ok_or("missing --id")?;
    let name = flag(args, "--name").unwrap_or(id);
    let zone = flag(args, "--zone").unwrap_or("vpn");
    init_plugin_dir(Path::new(dir), id, name, zone).map_err(|e| e.to_string())?;
    out_line(&format!("initialized plugin `{id}` in {dir}"));
    Ok(())
}

fn cmd_keygen(args: &[String]) -> Result<(), String> {
    let (priv_hex, pub_hex) = generate_keypair_hex().map_err(|error| error.to_string())?;
    if let Some(dir) = flag(args, "--out") {
        let base = Path::new(dir);
        fs::create_dir_all(base).map_err(|e| e.to_string())?;
        fs::write(base.join("signing.key"), &priv_hex).map_err(|e| e.to_string())?;
        fs::write(base.join("public.key"), &pub_hex).map_err(|e| e.to_string())?;
        out_line(&format!("wrote keypair to {dir} (public: {pub_hex})"));
    } else {
        out_line(&format!("private={priv_hex}\npublic={pub_hex}"));
    }
    Ok(())
}

fn cmd_build(args: &[String]) -> Result<(), String> {
    let dir = args.first().ok_or("missing plugin directory")?;
    let out = flag(args, "--out").ok_or("missing --out <file.acpkg>")?;
    let signing_key = match flag(args, "--key") {
        Some(path) => {
            let hex = fs::read_to_string(path).map_err(|e| e.to_string())?;
            Some(parse_signing_key(&hex).map_err(|e| e.to_string())?)
        }
        None => None,
    };
    let built = pack_plugin_dir(Path::new(dir), signing_key.as_ref()).map_err(|e| e.to_string())?;
    let out_path = Path::new(out);
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(out_path, &built.bytes).map_err(|e| e.to_string())?;
    fs::write(format!("{out}.sha256"), &built.sha256).map_err(|e| e.to_string())?;
    if let Some(sig) = &built.signature {
        fs::write(format!("{out}.sig"), sig).map_err(|e| e.to_string())?;
    }
    out_line(&format!(
        "built {} v{} ({} bytes, sha256={})",
        built.manifest.id,
        built.manifest.version,
        built.bytes.len(),
        built.sha256
    ));
    Ok(())
}

fn cmd_verify(args: &[String]) -> Result<(), String> {
    let file = args.first().ok_or("missing .acpkg path")?;
    let bytes = fs::read(file).map_err(|e| e.to_string())?;
    let signature = PackageSignature {
        public_key_hex: flag(args, "--pubkey").ok_or("missing --pubkey <hex>")?,
        signature_hex: flag(args, "--sig").ok_or("missing --sig <hex>")?,
    };
    let extracted = verify_and_extract(&bytes, None, signature).map_err(|e| e.to_string())?;
    out_line(&format!(
        "verified {} v{} (runtime={}, zone={}, sha256={})",
        extracted.manifest.id,
        extracted.manifest.version,
        extracted.manifest.runtime,
        extracted.manifest.network.default_min_zone,
        extracted.sha256
    ));
    Ok(())
}

fn cmd_publish(args: &[String]) -> Result<(), String> {
    let dir = args.first().ok_or("missing packages directory")?;
    let out = flag(args, "--out").ok_or("missing --out <index.json>")?;
    let base_url = flag(args, "--base-url").ok_or("missing --base-url")?;
    let key_path = flag(args, "--key").ok_or("missing --key <signing.key>")?;
    let name = flag(args, "--name").unwrap_or("a.cloud Registry");
    let key_hex = fs::read_to_string(key_path).map_err(|e| e.to_string())?;
    let key = parse_signing_key(&key_hex).map_err(|e| e.to_string())?;
    let mut pkgs: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|item| item.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("acpkg"))
        .collect();
    pkgs.sort();
    let (index, json, sig) =
        build_signed_registry_index(name, base_url, &pkgs, &key).map_err(|e| e.to_string())?;
    fs::write(out, &json).map_err(|e| e.to_string())?;
    fs::write(format!("{out}.sig"), &sig).map_err(|e| e.to_string())?;
    out_line(&format!(
        "published {} package(s) to {out}",
        index.packages.len()
    ));
    Ok(())
}
