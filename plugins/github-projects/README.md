# GitHub for a.cloud Projects

Sync **GitHub pull requests**, CI check runs, and smart commits directly onto **a.cloud Projects** boards and issue sidebars.

## Capabilities

- **Issue Development Sidebar (`projects.issue.sidebar`)** — See linked PRs, review approvals, and CI status badges directly on every Projects issue.
- **GitHub Sync App (`app.main`)** — Monitor repository sync status and webhook deliveries at `/apps/github-projects`.
- **Automation & Webhooks** — Receives signed GitHub webhooks at `/plugins/github-projects/webhooks/github` and triggers `pr.merged` / `ci.failed` rules.
- **AI Tool (`pr_status`)** — Query linked pull request review and CI status for any issue key from the a.cloud AI companion.

## Configuration

| Field | Required | Description |
| --- | --- | --- |
| `org` | Yes | GitHub organization or owner slug |
| `token` | Yes | Scoped GitHub personal access token (stored sealed in the vault) |
| `webhook_secret` | No | HMAC secret used to verify incoming GitHub webhooks |
