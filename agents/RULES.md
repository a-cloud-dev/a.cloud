# Rules for work in the cloud

The lead session gives the task, reviews and merges. Read `AGENTS.md` first: it holds here too.

1. One session, one branch, the one named in its file. Never push to `main` or to a branch of somebody else, never force push, never rewrite pushed commits, never delete branches. No pull requests, no releases, no tags.
2. **No GitHub Actions.** They are off. Do not turn them on, do not start a workflow.
3. Your machine is your own: run everything, in full. PostgreSQL 17 with `DATABASE_URL`, one database server of your own. `CARGO_TARGET_DIR` stays inside your checkout. No mocks of our own code, no code comments, no `unwrap` or `expect` in helpers of tests, no type assertions in TypeScript.
4. Red first: a fault gets a test that fails on the old code. Say which tests you have seen red.
5. Nothing new is downloaded beyond what the lock files and `deploy/Dockerfile` name, and the tools needed to build. A new crate or package: ask.
6. `AGENTS.md`, rules and allowlists of `cargo xtask verify` are changed only where your task says so. Need more: ask.
7. Nobody uses a.cloud yet: no compatibility layers, no old beside new.
8. Findings that weaken security go into `agents/status/<name>.md` as one line without the way of exploiting them, and are mended by you if they lie in your files.
9. Commit in steps that build, push each. End commit messages with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.
10. Report in `agents/status/<name>.md` on your branch, at most 25 lines, pushed with every step: done with hash, numbers before and after, what ran and with which result, **what did not run**, questions each with the answer you take if nobody replies. Never say green for something that did not run.
11. Answers and new orders arrive on branch `lead/briefs`, file `agents/<name>.md`, newest on top. Before you end a turn, wait for news in the background: fetch `lead/briefs` every two minutes for up to 50 minutes, and go on when it changed. Do not stop while something of your task is open.
