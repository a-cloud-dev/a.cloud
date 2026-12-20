# Pull-request checks

The **ci** check is the stable merge gate. It fails unless every selected job succeeds. A cancelled, failed or unexpectedly skipped selected job blocks it; the planner and its tests must also pass.

For pull requests, the planner reads every path in the Git diff from the PR's merge base to its head, not the GitHub changed-files list. Renames are counted as a removal and an addition, and a PR with more than 300 files is read in full. The planner uses the classifier from the PR's base commit. If that file, the Git objects, a unique merge base or an intact diff cannot be verified, CI runs all checks.

- **Public Pages:** changes inside `site/` run a Chromium test at the deployed `/a.cloud/` path, including catalog interactions, local media, responsive layout and accessibility checks. The job does not deploy.
- **Documentation:** ordinary Markdown does not rebuild the apps. Compatibility inventories and test contracts still run the full suite.
- **App:** app source and test changes run the existing `cargo xtask ci --skip-engines` checks, including backend tests, the web build, stable verification and the dependency audit. Browser editor code also triggers real WASM checks.
- **Engines and editor:** changes to standalone engine probes run the engine job. Changes to the production editor also exercise the app, editor, engine and real-WASM checks.
- **Shared and unknown:** lockfiles, dependency manifests, shared libraries, Docker input, workflows and verification tools run all checks. Changes touching multiple areas run the union.

Main pushes, version-tag pushes and merge-queue events always run all checks. The editor-glue workflow runs no-op jobs for an unrelated PR so that its legacy check names still report; release images still get actual editor artifacts by default. GitHub Pages deployment remains a separate workflow.

To test the selection rules locally, run `python3 .github/scripts/test-ci-paths.py`.
