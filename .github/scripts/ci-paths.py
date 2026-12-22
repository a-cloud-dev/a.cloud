import os
import re
import subprocess
import sys
from pathlib import PurePosixPath

GROUPS = frozenset({"app", "editor", "engines", "office", "wasm", "pages"})
DOCS = frozenset({"README.md", "CHANGELOG.md"})
SHARED_NAMES = frozenset({
    "Cargo.lock", "Cargo.toml", "deny.toml", "clippy.toml", "rust-toolchain",
    "rust-toolchain.toml", "package.json", "pnpm-lock.yaml", "package-lock.json",
    "yarn.lock", "bun.lock", "bun.lockb", ".npmrc", ".nvmrc",
})
APP_CRATES = frozenset({"dav", "mail", "matrix", "mcp", "embed", "extract", "render", "plugins"})
PROBES = frozenset({"word", "grid", "deck", "pdf"})
EDITOR_REGIONS = frozenset({"office", "editing", "editor", "richtext", "office-shell"})
SHA = re.compile(r"[0-9a-f]{40}")


def for_path(path):
    parts = PurePosixPath(path).parts
    if not parts or path != "/".join(parts) or ".." in parts:
        return GROUPS
    if any(part in SHARED_NAMES for part in parts) or any(
        part.startswith(("Dockerfile", "compose.")) or part in {"build.rs", "build.sh", "Makefile"}
        for part in parts
    ):
        return GROUPS
    if parts[0] == "site" and len(parts) > 1:
        return {"pages"}
    if path in DOCS or (
        len(parts) > 1 and parts[0] == "docs" and path.endswith(".md")
    ):
        return set()
    if len(parts) > 3 and parts[:2] == ("crates", "engines") and parts[2] in PROBES and parts[3] in {"src", "tests"}:
        return {"engines"}
    if len(parts) > 2 and parts[:2] in {("crates", "editor"), ("crates", "engines")}:
        selected = {"app", "editor", "engines", "wasm"}
        return selected if "pdf" in parts or PurePosixPath(path).stem == "pdf" or parts[-1].startswith("pdf_") else selected | {"office"}
    if len(parts) > 2 and parts[0] == "crates" and parts[1] in APP_CRATES and parts[2] in {"src", "tests"}:
        return {"app"}
    if len(parts) > 2 and parts[0] == "server" and parts[1] in {"src", "resources", "tests", "public"}:
        if parts[:3] in {("server", "resources", "views"), ("server", "public", "engine-fonts"), ("server", "src", "config")}:
            return GROUPS
        office = {"app", "wasm", "office"}
        if parts[:3] in {("server", "resources", "e2e"), ("server", "resources", "dev")}:
            name = parts[-1]
            if name in {"helpers.ts", "00-setup.spec.ts", "drive-journeys.spec.ts"} or name.startswith(
                ("editor-", "sheet-", "word-", "deck-")
            ):
                return {"app", "wasm"} if name.startswith("editor-pdf-") else office
        if any(any(name == region or name.startswith((region + "_", region + "-", region + ".")) for region in EDITOR_REGIONS) for name in parts):
            return {"app", "wasm"} if "pdf" in parts or parts[-1].startswith(("pdf_", "pdf-")) else office
        if parts[:4] in {("server", "resources", "js", "ui"), ("server", "resources", "js", "generated")} or parts[:3] == ("server", "resources", "css") or parts[:5] in {
            ("server", "resources", "js", "features", "files"), ("server", "resources", "js", "features", "shell"),
        }:
            return office
        return {"app"}
    return GROUPS


def classify(paths):
    if not paths:
        return GROUPS
    return frozenset().union(*(for_path(path) for path in paths))


def git(*args):
    return subprocess.run(("git", *args), check=True, stdout=subprocess.PIPE, timeout=30).stdout


def nul_paths(raw):
    if raw and not raw.endswith(b"\0"):
        raise ValueError("incomplete Git diff")
    return [value.decode("utf-8", errors="strict") for value in raw.split(b"\0")[:-1]]


def working_paths():
    changed = git("diff", "--name-only", "--no-renames", "-z", "HEAD", "--")
    untracked = git("ls-files", "--others", "--exclude-standard", "--full-name", "-z")
    return nul_paths(changed) + nul_paths(untracked)


def discover(base, head):
    if not SHA.fullmatch(base) or not SHA.fullmatch(head):
        raise ValueError("invalid Git object identifier")
    bases = git("merge-base", "--all", base, head).decode("ascii").splitlines()
    if len(bases) != 1 or not SHA.fullmatch(bases[0]):
        raise ValueError("no unambiguous merge base")
    raw = git("diff", "--name-only", "--no-renames", "-z", bases[0], head, "--")
    return nul_paths(raw)


def select(event, base, head, worktree=False):
    if event != "pull_request":
        return GROUPS
    try:
        return classify(discover(base, head) + (working_paths() if worktree else []))
    except (OSError, ValueError, subprocess.SubprocessError):
        return GROUPS


if __name__ == "__main__":
    selected = select(os.environ["EVENT_NAME"], os.environ.get("BASE_SHA", ""), os.environ.get("HEAD_SHA", ""), os.environ.get("CI_PATHS_WORKTREE") == "1")
    for group in sorted(GROUPS):
        print(f"{group}={str(group in selected).lower()}")
    print("Selected checks:", ", ".join(sorted(selected)) or "documentation only", file=sys.stderr)
