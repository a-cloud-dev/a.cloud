import os
import re
import subprocess
import sys
from pathlib import PurePosixPath

GROUPS = frozenset({"app", "editor", "engines", "wasm", "pages"})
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
        return {"app", "editor", "engines", "wasm"}
    if len(parts) > 2 and parts[0] == "crates" and parts[1] in APP_CRATES and parts[2] in {"src", "tests"}:
        return {"app"}
    if len(parts) > 2 and parts[0] == "server" and parts[1] in {"src", "resources", "tests", "public"}:
        if parts[:3] in {("server", "resources", "views"), ("server", "public", "engine-fonts"), ("server", "src", "config")}:
            return GROUPS
        if any(any(name == region or name.startswith((region + "_", region + "-", region + ".")) for region in EDITOR_REGIONS) for name in parts):
            return {"app", "wasm"}
        if parts[:4] in {("server", "resources", "js", "ui"), ("server", "resources", "js", "generated")} or parts[:3] == ("server", "resources", "css"):
            return {"app", "wasm"}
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


PDF_FILES = frozenset({
    ".github/scripts/ci-paths.py", ".github/scripts/test-ci-paths.py",
    ".github/workflows/editor-glue.yml", ".github/workflows/pdf-drive.yml",
    "Cargo.lock", "Cargo.toml", ".cargo/config.toml", "rust-toolchain.toml",
    "deploy/Dockerfile", "deploy/Dockerfile.db",
    "scripts/suite_plugins.py", "plugins/native.lock",
    "crates/api/src/editing.rs", "crates/api/src/files.rs",
    "crates/editor/host/src/host.rs", "crates/editor/host/src/kind.rs",
    "crates/editor/host/src/lib.rs", "crates/editor/host/src/classify.rs",
    "crates/office/src/lib.rs", "server/src/routes/editing.rs", "server/src/routes/web.rs",
    "server/src/routes/identity.rs", "server/src/routes/plugins.rs",
    "server/src/app.rs", "server/src/http/mod.rs", "server/src/routes/mod.rs",
    "server/src/http/handlers/setup.rs", "server/src/http/handlers/files.rs",
    "server/src/http/handlers/file_content.rs", "server/src/http/handlers/file_relocations.rs",
    "server/src/http/handlers/office_bytes.rs", "server/src/http/handlers/office_editors.rs",
    "server/src/support/file_save.rs", "server/src/support/office_save.rs",
    "server/resources/e2e/00-setup.spec.ts",
    "server/resources/e2e/helpers.ts", "server/playwright.config.ts",
    "server/resources/js/features/shell/SuiteBarControls.tsx",
    "server/resources/js/ui/PresenceStack.tsx",
    "server/scripts/engineStub.ts", "server/scripts/real-server.ts", "server/vite.config.ts",
    "server/Cargo.toml", "server/package.json", "server/pnpm-lock.yaml",
})

PDF_PREFIXES = (
    "crates/api/src/office/", "crates/core/migrations/", "crates/core/src/editing/",
    "crates/core/src/files/", "crates/core/src/iam/", "crates/core/src/identity/",
    "crates/editor/wasm/", "crates/editor/protocol/", "crates/editor/host/src/pdf",
    "crates/editor/host/tests/pdf", "crates/engines/pdf/", "crates/office/src/pdf/",
    "server/resources/css/", "server/resources/views/", "server/resources/js/features/files/",
    "server/resources/js/features/office/", "server/resources/js/ui/editor/",
    "server/resources/js/i18n/en/office", "server/resources/js/i18n/de/office",
    "server/resources/js/i18n/en/editorCmdPdf", "server/resources/js/i18n/de/editorCmdPdf",
    "server/resources/e2e/editor-pdf-",
    "server/tests/fixtures/pdf/", "server/src/http/server/", "server/src/config/",
)


def concerns_pdf_drive(path):
    parts = PurePosixPath(path).parts
    if not parts or path != "/".join(parts) or ".." in parts:
        return True
    if parts[:2] in {("crates", "editor"), ("crates", "engines")} and parts[-1] in SHARED_NAMES:
        return True
    return path in PDF_FILES or path.startswith(PDF_PREFIXES)


def select_pdf_drive(event, base, head):
    if event != "pull_request":
        return True
    try:
        paths = discover(base, head)
        return not paths or any(concerns_pdf_drive(path) for path in paths)
    except (OSError, ValueError, subprocess.SubprocessError):
        return True


if __name__ == "__main__":
    args = os.environ["EVENT_NAME"], os.environ.get("BASE_SHA", ""), os.environ.get("HEAD_SHA", "")
    if sys.argv[1:] == ["--pdf-drive"]:
        print(f"pdf={str(select_pdf_drive(*args)).lower()}")
        sys.exit(0)
    if sys.argv[1:]:
        sys.exit("Unrecognized CI planner option")
    selected = select(*args, os.environ.get("CI_PATHS_WORKTREE") == "1")
    for group in sorted(GROUPS):
        print(f"{group}={str(group in selected).lower()}")
    print("Selected checks:", ", ".join(sorted(selected)) or "documentation only", file=sys.stderr)
