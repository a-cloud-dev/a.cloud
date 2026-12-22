"""Install pinned native source plugins before building a.cloud."""

import argparse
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
LIGHTHOUSE = ("forms", "github-projects", "paperless-ngx")
FIXTURES = Path("server/tests/fixtures/lighthouse")
FIXTURE_LOCK = ROOT / "plugins/lighthouse.lock"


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
    }
    return files, meta


def format_row(meta):
    base = ", ".join(json.dumps(s, ensure_ascii=False) for s in meta["base"])
    icon = json.dumps(meta["icon_url"], ensure_ascii=False)
    shots = ", ".join(json.dumps(s, ensure_ascii=False) for s in meta["screenshots"])
    return (
        f"({base}, {icon}, &[{shots}], "
        f"{opt_rust(meta['video_url'])}, {opt_rust(meta['readme_url'])}, {opt_rust(meta['home_url'])})"
    )


def digest(data):
    return hashlib.sha256(data).hexdigest()


def install(files, state=STATE):
    previous = json.loads(state.read_text()) if state.exists() else {}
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
    state.write_text(json.dumps(desired, sort_keys=True, indent=2) + "\n")


def lighthouse_fixtures(repo):
    files = {}
    for name in LIGHTHOUSE:
        source = repo / "plugins" / name
        paths = [source / filename for filename in ("plugin.toml", "plugin.wat", "README.md")]
        paths.extend(sorted((source / "assets").rglob("*")))
        for path in paths:
            if path.is_symlink() or path.resolve() != path:
                raise ValueError(f"Unsupported fixture path {path}")
            if not path.is_dir():
                files[FIXTURES / name / path.relative_to(source)] = path.read_bytes()
    install(files, ROOT / FIXTURES / ".installed.json")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, help="Local development checkout of a-cloud-dev/plugins")
    parser.add_argument("--test-fixtures", action="store_true", help="Install pinned lighthouse integration-test sources")
    args = parser.parse_args()
    lock = tomllib.loads(LOCK.read_text())
    files, rows = {}, []
    with tempfile.TemporaryDirectory() as created:
        tmp = Path(created).resolve()
        for name in NAMES:
            pin = lock[name]
            repo = args.source or tmp / pin["commit"]
            if not args.source and not repo.exists():
                repo.mkdir()
                checkout(repo, pin["commit"])
            sources, meta = collect(repo, name, None if args.source else pin["version"])
            if sources.keys() & files.keys():
                raise ValueError(f"Overlapping source files in {name}")
            files.update(sources)
            rows.append(format_row(meta))
            print(f"{name} {meta['base'][-1]} ({len(sources)} files)")
        if args.test_fixtures:
            revision = tomllib.loads(FIXTURE_LOCK.read_text())["commit"]
            repo = tmp / revision
            if not repo.exists():
                repo.mkdir()
                checkout(repo, revision)
            lighthouse_fixtures(repo)
    files[Path("server/src/http/handlers/suite_plugins.in")] = ("[\n" + ",\n".join(rows) + "\n]\n").encode()
    install(files)


if __name__ == "__main__":
    main()
