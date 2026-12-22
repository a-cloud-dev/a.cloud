import importlib.util
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.dont_write_bytecode = True

spec = importlib.util.spec_from_file_location("ci_paths", Path(__file__).with_name("ci-paths.py"))
ci = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ci)


class PlanTests(unittest.TestCase):
    def test_docs_and_site(self):
        self.assertEqual(ci.classify(["README.md", "docs/ux-editors.md"]), set())
        self.assertEqual(ci.classify(["docs/ux-editors.md", "site/catalog/index.html"]), {"pages"})

    def test_app_and_engine_source_union(self):
        self.assertEqual(ci.classify(["server/src/http/handlers/calendar.rs"]), {"app"})
        self.assertEqual(ci.classify(["crates/engines/grid/src/lib.rs"]), {"engines"})
        self.assertEqual(ci.classify([
            "crates/engines/grid/src/lib.rs", "server/src/http/handlers/calendar.rs",
        ]), {"app", "engines"})
        self.assertEqual(ci.classify([
            "crates/editor/host/src/document.rs", "site/catalog/app.js",
        ]), ci.GROUPS)
        self.assertEqual(ci.classify(["server/resources/js/features/office/editor.ts"]), {"app", "wasm", "office"})

    def test_office_paths_and_pdf_only(self):
        for path in [
            "server/resources/e2e/editor-word-comments-drive.spec.ts",
            "server/resources/e2e/editor-sheet-real.spec.ts",
            "server/resources/e2e/editor-deck-real.spec.ts",
            "server/resources/e2e/fixtures/sheet-budget.xlsx",
            "server/resources/js/features/office/engine/adapters/document/index.ts",
            "server/resources/js/features/files/BrowserSurface.tsx",
            "server/resources/js/ui/editor/EditorHost.tsx",
        ]:
            with self.subTest(path=path):
                self.assertTrue({"office", "wasm"}.issubset(ci.classify([path])))
        for path in [
            "server/resources/e2e/editor-pdf-source-text-drive.spec.ts",
            "server/resources/js/features/office/engine/adapters/pdf/index.ts",
            "crates/editor/host/src/pdf.rs",
        ]:
            with self.subTest(path=path):
                self.assertNotIn("office", ci.classify([path]))

    def test_lock_shared_and_unknown(self):
        for path in [
            "Cargo.lock", "crates/editor/Cargo.lock", "server/pnpm-lock.yaml", "site/package-lock.json",
            "crates/editor/wasm/build.sh",
            "crates/core/src/lib.rs", "crates/api/routes.toml", "docs/feature-map.toml",
            ".github/workflows/pages.yml", ".github/scripts/ci-paths.py", "scripts/check-public-catalog.mjs",
            "deploy/Dockerfile", "xtask/src/lib.rs", "server/new-component",
        ]:
            with self.subTest(path=path):
                self.assertEqual(ci.classify(["site/style.css", path]), ci.GROUPS)
        self.assertEqual(ci.classify([]), ci.GROUPS)
        self.assertEqual(ci.select("push", "", ""), ci.GROUPS)
        self.assertEqual(ci.select("merge_group", "", ""), ci.GROUPS)

    def test_detection_failure(self):
        self.assertEqual(ci.select("pull_request", "unsafe", ""), ci.GROUPS)
        with patch.object(ci, "git", side_effect=subprocess.CalledProcessError(1, ["git"])):
            self.assertEqual(ci.select("pull_request", "0" * 40, "1" * 40), ci.GROUPS)
        with patch.object(ci, "git", side_effect=[b"0" * 40 + b"\n", b"site/index.html"]):
            self.assertEqual(ci.select("pull_request", "0" * 40, "1" * 40), ci.GROUPS)
        with patch.object(ci, "git", return_value=b"0" * 40 + b"\n" + b"1" * 40 + b"\n"):
            self.assertEqual(ci.select("pull_request", "0" * 40, "1" * 40), ci.GROUPS)

    def test_complete_real_diff_and_both_sides_of_rename(self):
        previous = Path.cwd()
        with tempfile.TemporaryDirectory() as temp:
            try:
                os.chdir(temp)
                ci.git("init", "--quiet")
                ci.git("config", "user.name", "CI Test")
                ci.git("config", "user.email", "test@example.invalid")
                app = Path("server/src/from.txt")
                app.parent.mkdir(parents=True)
                app.write_text("unchanged content")
                ci.git("add", "--all")
                ci.git("commit", "--quiet", "-m", "base")
                base = ci.git("rev-parse", "HEAD").decode().strip()
                site = Path("site")
                site.mkdir()
                app.rename(site / "renamed.txt")
                for i in range(310):
                    (site / f"{i:03}.txt").touch()
                (site / "$(echo x)\n name.txt").touch()
                ci.git("add", "--all")
                ci.git("commit", "--quiet", "-m", "changes")
                head = ci.git("rev-parse", "HEAD").decode().strip()
                paths = ci.discover(base, head)
                self.assertEqual(len(paths), 313)
                self.assertIn("site/$(echo x)\n name.txt", paths)
                self.assertIn("server/src/from.txt", paths)
                self.assertIn("site/renamed.txt", paths)
                self.assertEqual(ci.select("pull_request", base, head), {"pages", "app"})
                Path("zz-unknown-build-input").touch()
                ci.git("add", "--all")
                ci.git("commit", "--quiet", "-m", "required path after the first 300")
                head = ci.git("rev-parse", "HEAD").decode().strip()
                self.assertGreater(ci.discover(base, head).index("zz-unknown-build-input"), 300)
                self.assertEqual(ci.select("pull_request", base, head), ci.GROUPS)
                self.assertEqual(ci.select("pull_request", head, head, worktree=True), ci.GROUPS)
                Path("site/uncommitted.txt").touch()
                self.assertEqual(ci.select("pull_request", head, head, worktree=True), {"pages"})
                Path("server/src").mkdir(parents=True, exist_ok=True)
                Path("server/src/new.rs").touch()
                ci.git("add", "server/src/new.rs")
                self.assertEqual(ci.select("pull_request", head, head, worktree=True), {"pages", "app"})
                self.assertEqual(ci.select("pull_request", head, head), ci.GROUPS)
            finally:
                os.chdir(previous)


class WorkflowShellTests(unittest.TestCase):
    def shell(self, first_line, environment):
        workflow = Path(__file__).resolve().parents[1] / "workflows/ci.yml"
        lines = workflow.read_text().splitlines()
        at = lines.index("          " + first_line)
        commands = []
        for line in lines[at:]:
            if not line.startswith("          "):
                break
            commands.append(line[10:])
        return subprocess.run(
            ("bash", "-e", "-c", "\n".join(commands)),
            env={**os.environ, **environment},
            capture_output=True,
            text=True,
        )

    def test_planner_failure_selects_every_job(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp, "outputs")
            result = self.shell('plan="$RUNNER_TEMP/acloud-ci-plan"', {
                "RUNNER_TEMP": temp,
                "GITHUB_OUTPUT": str(path),
                "EVENT_NAME": "pull_request",
                "BASE_SHA": "0" * 40,
                "HEAD_SHA": "1" * 40,
            })
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(set(path.read_text().splitlines()), {f"{group}=true" for group in ci.GROUPS})

    def test_required_summary_handles_skips_and_failures(self):
        environment = {
            "PLAN_RESULT": "success", "POLICY_RESULT": "success",
            "PAGES_SELECTED": "true", "PAGES_RESULT": "success",
            "OFFICE_SELECTED": "false", "OFFICE_RESULT": "skipped",
            "APP_SELECTED": "false", "APP_RESULT": "skipped",
            "EDITOR_SELECTED": "false", "EDITOR_RESULT": "skipped",
            "ENGINES_SELECTED": "false", "ENGINES_RESULT": "skipped",
            "WASM_SELECTED": "false", "GLUE_RESULT": "success", "WASM_RESULT": "skipped",
        }
        passed = self.shell("status=0", environment)
        self.assertEqual(passed.returncode, 0, passed.stderr)
        for override in [
            {"PAGES_RESULT": "failure"}, {"PAGES_RESULT": "skipped"}, {"PAGES_RESULT": "cancelled"},
            {"APP_SELECTED": ""}, {"PLAN_RESULT": "failure"}, {"POLICY_RESULT": "failure"},
            {"WASM_SELECTED": "true", "GLUE_RESULT": "failure"},
            {"OFFICE_SELECTED": "true", "OFFICE_RESULT": "skipped"},
        ]:
            with self.subTest(override=override):
                self.assertEqual(self.shell("status=0", {**environment, **override}).returncode, 1)


if __name__ == "__main__":
    unittest.main()
