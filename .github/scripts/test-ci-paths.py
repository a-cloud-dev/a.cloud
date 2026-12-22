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
        self.assertEqual(ci.classify(["server/resources/js/features/office/editor.ts"]), {"app", "wasm"})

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

    def test_pdf_drive_selection(self):
        for path in [
            ".github/workflows/pdf-drive.yml", ".github/workflows/editor-glue.yml",
            "crates/editor/host/src/pdf_pages.rs", "crates/editor/host/src/lib.rs",
            "crates/editor/wasm/build.sh", "crates/engines/pdf/src/lib.rs",
            "crates/core/migrations/0001_core.sql", "crates/core/src/files/mod.rs",
            "server/src/http/handlers/office_bytes.rs", "server/src/http/handlers/files.rs",
            "server/resources/js/features/files/officePath.ts",
            "server/resources/js/features/office/engine/adapters/pdf/Rail.tsx",
            "server/resources/e2e/editor-pdf-drive.spec.ts", "server/resources/e2e/helpers.ts",
            "server/resources/e2e/editor-pdf-real.spec.ts",
            "server/resources/e2e/editor-pdf-source-text-drive.spec.ts",
            "server/tests/fixtures/pdf/form.pdf", "server/pnpm-lock.yaml", "Cargo.lock",
        ]:
            with self.subTest(path=path):
                self.assertTrue(ci.concerns_pdf_drive(path))
        for path in [
            "site/catalog/index.html", "site/package-lock.json", "docs/pdf-notes.md",
            "server/src/http/handlers/calendar.rs", "crates/engines/deck/src/lib.rs",
            "crates/editor/host/src/spreadsheet_view.rs", "server/resources/e2e/mail.spec.ts",
        ]:
            with self.subTest(path=path):
                self.assertFalse(ci.concerns_pdf_drive(path))
        self.assertTrue(ci.select_pdf_drive("workflow_dispatch", "", ""))
        self.assertTrue(ci.select_pdf_drive("pull_request", "unsafe", ""))

    def test_pdf_drive_uses_complete_diff_and_rename_sources(self):
        previous = Path.cwd()
        with tempfile.TemporaryDirectory() as temp:
            try:
                os.chdir(temp)
                ci.git("init", "--quiet")
                ci.git("config", "user.name", "CI Test")
                ci.git("config", "user.email", "test@example.invalid")
                root = Path("server/tests/fixtures/pdf")
                root.mkdir(parents=True)
                fixture = root / "synthetic.pdf"
                fixture.write_text("unchanged")
                ci.git("add", "--all")
                ci.git("commit", "--quiet", "-m", "base")
                base = ci.git("rev-parse", "HEAD").decode().strip()
                docs = Path("docs")
                docs.mkdir()
                for i in range(310):
                    (docs / f"{i:03}.md").touch()
                ci.git("add", "--all")
                ci.git("commit", "--quiet", "-m", "unrelated changes")
                head = ci.git("rev-parse", "HEAD").decode().strip()
                self.assertFalse(ci.select_pdf_drive("pull_request", base, head))
                fixture.rename(docs / "former-fixture.md")
                ci.git("add", "--all")
                ci.git("commit", "--quiet", "-m", "rename fixture out of PDF directory")
                head = ci.git("rev-parse", "HEAD").decode().strip()
                self.assertGreater(ci.discover(base, head).index(str(fixture)), 300)
                self.assertTrue(ci.select_pdf_drive("pull_request", base, head))
            finally:
                os.chdir(previous)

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
    def shell(self, first_line, environment, filename="ci.yml"):
        workflow = Path(__file__).resolve().parents[1] / "workflows" / filename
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

    def test_pdf_drive_workflow_fails_open_without_trusted_policy(self):
        for event in ["pull_request", "workflow_dispatch"]:
            with self.subTest(event=event), tempfile.TemporaryDirectory() as temp:
                path = Path(temp, "outputs")
                result = self.shell('classifier="$RUNNER_TEMP/acloud-pdf-paths.py"', {
                    "RUNNER_TEMP": temp,
                    "GITHUB_OUTPUT": str(path),
                    "EVENT_NAME": event,
                    "BASE_SHA": "0" * 40,
                    "HEAD_SHA": "1" * 40,
                }, "pdf-drive.yml")
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(path.read_text().strip(), "pdf=true")

    def test_pdf_drive_summary_requires_selected_wasm_and_browser_jobs(self):
        for result, plan, selected, glue, browser in [
            (0, "success", "false", "skipped", "skipped"),
            (0, "success", "true", "success", "success"),
            (1, "success", "true", "failure", "skipped"),
            (1, "success", "true", "success", "failure"),
            (1, "success", "true", "success", "cancelled"),
            (1, "success", "", "skipped", "skipped"),
            (1, "failure", "false", "skipped", "skipped"),
        ]:
            with self.subTest(plan=plan, selected=selected, glue=glue, browser=browser):
                command = self.shell('case "$PLAN:$SELECTED:$GLUE:$BROWSER" in', {
                    "PLAN": plan, "SELECTED": selected, "GLUE": glue, "BROWSER": browser,
                }, "pdf-drive.yml")
                self.assertEqual(command.returncode, result, command.stderr)

    def test_required_summary_handles_skips_and_failures(self):
        environment = {
            "PLAN_RESULT": "success", "POLICY_RESULT": "success",
            "PAGES_SELECTED": "true", "PAGES_RESULT": "success",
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
        ]:
            with self.subTest(override=override):
                self.assertEqual(self.shell("status=0", {**environment, **override}).returncode, 1)


if __name__ == "__main__":
    unittest.main()
