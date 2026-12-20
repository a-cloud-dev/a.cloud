"""Install pinned native source plugins before building a.cloud."""

import argparse
from datetime import date
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
LOCK = ROOT / "plugins/native.lock"
STATE = ROOT / ".suite-plugins.json"
REPOSITORY = "https://github.com/a-cloud-dev/plugins.git"
NAMES = ("wiki", "projects")


def checkout(repo, revision):
    if not re.fullmatch("[0-9a-f]{40}", revision):
        raise ValueError(f"Expected full Git commit, got {revision}")
    for command in [
        ["init", "-q"],
        ["fetch", "-q", "--depth=1", "--no-tags", REPOSITORY, revision],
        ["checkout", "-q", "--detach", revision],
    ]:
        subprocess.run(["git", *command], cwd=repo, check=True)


def opt_rust(value):
    return "None" if value is None else f"Some({json.dumps(value, ensure_ascii=False)})"


def localized(value, predicate):
    return (
        isinstance(value, dict)
        and len(value) <= 16
        and all(
            re.fullmatch(r"[a-z]{2,3}(?:-[a-zA-Z0-9]{2,8})*", locale)
            and len(locale) <= 20
            and predicate(translation)
            for locale, translation in value.items()
        )
    )


def valid_text(value, limit):
    return (
        isinstance(value, str)
        and value.strip()
        and len(value) <= limit
        and all(char == "\n" or char.isprintable() for char in value)
    )


def valid_date(value):
    if not isinstance(value, str) or not re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}", value):
        return False
    try:
        date.fromisoformat(value)
    except ValueError:
        return False
    return True


def showcase(manifest, name):
    descriptions = manifest.get("descriptions", {})
    if not localized(descriptions, lambda value: valid_text(value, 2000)):
        raise ValueError(f"Invalid descriptions for {name}")
    changelog = manifest.get("changelog", [])
    if not isinstance(changelog, list) or len(changelog) > 30:
        raise ValueError(f"Invalid changelog for {name}")
    versions = set()
    for release in changelog:
        if not isinstance(release, dict):
            raise ValueError(f"Invalid changelog release for {name}")
        version = release.get("version")
        released = release.get("date")
        entries = release.get("entries")
        if (
            not valid_text(version, 32)
            or any(char.isspace() for char in version)
            or version in versions
            or (released is not None and not valid_date(released))
            or not entries
            or not localized(
                entries,
                lambda value: isinstance(value, list)
                and 0 < len(value) <= 25
                and all(valid_text(entry, 500) for entry in value),
            )
        ):
            raise ValueError(f"Invalid changelog release for {name}")
        versions.add(version)
    return descriptions, changelog


def collect(directory, name, version):
    plugin = directory / "plugins" / name
    definition = plugin / "native.toml"
    if not definition.is_file():
        definition = plugin / "plugin.toml"
    manifest = tomllib.loads(definition.read_text())
    if (manifest["id"], manifest["runtime"]) != (name, "native"):
        raise ValueError(f"Invalid native plugin {name}")
    if version and manifest["version"] != version:
        raise ValueError(f"{name} version differs from lock")
    base_meta = tuple(manifest[k] for k in ("id", "name", "category", "description", "version"))
    if not all(isinstance(v, str) and v.isprintable() for v in base_meta):
        raise ValueError(f"Invalid metadata for {name}")
    descriptions, changelog = showcase(manifest, name)
    home = manifest.get("home")
    if home is not None and (not isinstance(home, str) or not home.startswith("/")):
        raise ValueError(f"Invalid home route for {name}: {home!r}")
    js = Path("server/resources/js")
    public = Path("server/public/suite-plugins") / name
    url_base = f"/suite-plugins/{name}"
    mounts = {
        "domain": Path("crates/core/src") / name,
        "features": js / "features" / name,
        "pages": js / "pages" / name,
        "i18n": js / "i18n",
        "layouts": js / "layouts",
        "handlers": Path("server/src/http/handlers"),
        "support": Path("server/src/support"),
        "policies": Path("server/src/policies"),
    }
    files = {}
    src = plugin / "src"
    for path in sorted(src.rglob("*")):
        if path.is_symlink():
            raise ValueError(f"Unsupported symlink {path}")
        if path.is_dir():
            continue
        rel = path.relative_to(src)
        if rel.as_posix() == "routes.rs":
            dest = Path(f"server/src/routes/{name}.rs")
        else:
            dest = mounts[rel.parts[0]].joinpath(*rel.parts[1:])
        files[dest] = path.read_bytes()
    icon = manifest["icon"]
    if not re.fullmatch(r"assets/[a-z0-9_-]+\.svg", icon):
        raise ValueError(f"Unsupported icon asset {icon}")
    files[public / icon] = (plugin / icon).read_bytes()
    screenshot_urls = []
    for screenshot in manifest.get("screenshots", []):
        if not re.fullmatch(r"docs/[a-z0-9_-]+\.webp", screenshot):
            raise ValueError(f"Unsupported screenshot asset {screenshot}")
        files[public / screenshot] = (plugin / screenshot).read_bytes()
        screenshot_urls.append(f"{url_base}/{screenshot}")
    video_url = None
    video = manifest.get("video")
    if video is not None:
        if not re.fullmatch(r"docs/[a-z0-9_-]+\.(mp4|webm)", video):
            raise ValueError(f"Unsupported video asset {video}")
        files[public / video] = (plugin / video).read_bytes()
        video_url = f"{url_base}/{video}"
    readme_url = None
    readme = plugin / "README.md"
    if readme.is_file():
        files[public / "README.md"] = readme.read_bytes()
        readme_url = f"{url_base}/README.md"
    for required in ("domain/mod.rs", "routes.rs", "features/index.ts"):
        if not (src / required).is_file():
            raise ValueError(f"{name} missing {required}")
    meta = {
        "base": base_meta,
        "icon_url": f"{url_base}/{icon}",
        "screenshots": screenshot_urls,
        "video_url": video_url,
        "readme_url": readme_url,
        "home_url": home,
        "descriptions": descriptions,
        "changelog": changelog,
    }
    return files, meta


def rust_str(value):
    return json.dumps(value, ensure_ascii=False)


def rust_map(items, value):
    pairs = ", ".join(f"({rust_str(key)}, {value(item)})" for key, item in sorted(items.items()))
    return f"&[{pairs}]"


def rust_strings(items):
    return "&[" + ", ".join(map(rust_str, items)) + "]"


def format_row(meta):
    base = ", ".join(rust_str(s) for s in meta["base"])
    descriptions = rust_map(meta["descriptions"], rust_str)
    changelog = ", ".join(
        f"({rust_str(release['version'])}, {opt_rust(release.get('date'))}, "
        f"{rust_map(release['entries'], rust_strings)})"
        for release in meta["changelog"]
    )
    return (
        f"({base}, {rust_str(meta['icon_url'])}, {rust_strings(meta['screenshots'])}, "
        f"{opt_rust(meta['video_url'])}, {opt_rust(meta['readme_url'])}, {opt_rust(meta['home_url'])}, "
        f"{descriptions}, &[{changelog}])"
    )


def digest(data):
    return hashlib.sha256(data).hexdigest()


def install(files):
    previous = json.loads(STATE.read_text()) if STATE.exists() else {}
    desired = {str(path): digest(data) for path, data in files.items()}
    managed = set(previous) | set(desired)
    ignored = subprocess.run(
        ["git", "check-ignore", "--stdin", "-z"], cwd=ROOT,
        input="\0".join(sorted(managed)).encode(), stdout=subprocess.PIPE, check=True,
    ).stdout.decode().split("\0")
    for rel in managed:
        path = ROOT / rel
        if rel not in ignored or path.resolve() != path or not path.is_relative_to(ROOT):
            raise ValueError(f"Refusing unmanaged path {rel}")
        if path.exists() and digest(path.read_bytes()) not in (previous.get(rel), desired.get(rel)):
            raise ValueError(f"Local changes in {rel}. Save them in the plugin checkout first.")
    for rel, data in files.items():
        path = ROOT / rel
        if not path.exists() or path.read_bytes() != data:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
    for rel in set(previous) - set(desired):
        (ROOT / rel).unlink(missing_ok=True)
    STATE.write_text(json.dumps(desired, sort_keys=True, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, help="Local development checkout of a-cloud-dev/plugins")
    args = parser.parse_args()
    lock = tomllib.loads(LOCK.read_text())
    files, rows = {}, []
    with tempfile.TemporaryDirectory() as tmp:
        for name in NAMES:
            pin = lock[name]
            repo = args.source or Path(tmp) / pin["commit"]
            if not args.source and not repo.exists():
                repo.mkdir()
                checkout(repo, pin["commit"])
            sources, meta = collect(repo, name, None if args.source else pin["version"])
            if sources.keys() & files.keys():
                raise ValueError(f"Overlapping source files in {name}")
            files.update(sources)
            rows.append(format_row(meta))
            print(f"{name} {meta['base'][-1]} ({len(sources)} files)")
    files[Path("server/src/http/handlers/suite_plugins.in")] = ("[\n" + ",\n".join(rows) + "\n]\n").encode()
    install(files)


if __name__ == "__main__":
    main()
