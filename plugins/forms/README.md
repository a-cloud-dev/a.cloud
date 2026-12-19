# Forms & Surveys for a.cloud

Create **publicly shareable forms and surveys** with a one-way security diode from the public zone into your internal Drive, Projects, and AI analytics.

## Capabilities

- **Sandboxed Public Form (`public.main`)** — Serves isolated, sandbox-CSP forms at `/p/forms/*` without exposing internal instance data.
- **One-Way Diode Outbox** — Public submissions are persisted in an append-only outbox so internal workers process them safely across network zones.
- **Responses Dashboard (`app.main`)** — Review and export responses inside `/apps/forms`.
- **AI Tool (`summarize_responses`)** — Turn survey responses into interactive charts and summaries inside the a.cloud AI assistant.

## Configuration

| Field | Required | Description |
| --- | --- | --- |
| `notify_email` | No | Optional recipient notified when new form responses arrive |

## Example form build

The example iframe uses the host’s Button, TextField and TextareaField components. Rebuild the self-contained asset from the server directory with `node scripts/forms/build.mjs`.
