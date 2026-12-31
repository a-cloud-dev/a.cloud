# Apps from a file

A **manager**, for example `terraform-prod`, keeps apps, their settings and their sources as a file says. It signs in at `/manage/v1` with a key that an administrator makes. An administrator uses the pages as before; what a file manages is locked there.

## Keys

- Made by an administrator with a fresh confirmation, shown once, kept as a hash, valid for a year at most. A key can be limited to networks and to named apps.
- A key ends when it is revoked, when its maker is removed, disabled or no longer an administrator, and when a backup is restored.
- After ten wrong keys in a minute from one address, further wrong ones are told to wait. The right key always opens. Each wrong one leaves a line in the log with the address, without the key.

| Ability | Allows |
| --- | --- |
| `apps:read` | Reading which apps are installed, how they are set up and which settings they offer |
| `apps:write` | Planning, and changing what an app already may do: a new or an earlier version that may do nothing more than the running one, settings, on and off, the same secret for the same address |
| `apps:approve` | Everything that lets an app do more: permissions, addresses, ports, servers and the own network, connections, events, public paths, calls from outside, functions for other apps, tools for AI agents, kinds of files, secrets for a new address, trust in a signing key |
| `sources:write` | Adding and moving sources. Only for keys that are not limited to named apps, as a source reaches every app |

`apps:write` together with `apps:approve` is nearly an administrator. No key deletes the data of an app, makes keys, touches sign-in or the trail, or reads content.

An app or a source that somebody set up by hand is taken over only by a key with the tick "may take over apps that are already set up".

Keys are made and revoked under "Managed from a file" in the administration. The page also shows apps that were stopped and since removed, with the way to hand them back.

## Plan and apply

1. `GET /manage/v1/state?set=main` gives the present state in the form of the file, `GET /manage/v1/apps/{id}/settings` the settings an app offers. Values of secrets are never given out.
2. `POST /manage/v1/plan` says what would change and changes nothing. It checks names, kinds and limits against the signed package of exactly the wanted version and lists every mistake at once. When the version changes it names dropped, renamed and newly required settings.
3. `POST /manage/v1/apply` carries out exactly the plan whose `seen` it is given. If anything changed since, it answers 409 with the code `changed` and does nothing.

- All apps of the file switch together or none does. New sources are saved just before that, in a step of their own. When the change fails, the source and the trust this run brought are taken back; if that is not possible, the answer says so.
- An app that was set up by hand is taken in first with `POST /manage/v1/adopt`.
- An app missing from the file stays, and the plan says so. With `remove` it is taken away; its data stays.
- Only the permissions, connections and events named in the file are given.
- A secret that belongs to a server is forgotten with this server. The plan names each one. A server that leaves the own network keeps its secret.
- A key for some apps gets the same 403 for every other app, installed or not. It is not told which other apps offer something.
- A new source is shown with its public key. An access inside its address is never given out; it stays when the file holds the address without it.
- A wrong file is answered with the place of the mistake, never with the value.
- A plan cannot tell whether the value of a secret changed. It says that the secret is written again.
- Pools are refused for now.

Each run is noted in the database. When its server dies half way, another server takes back what the run brought, about 40 seconds later, and the next plan of the set says so. Until then a second apply of the set is refused with `busy`; an administrator can end it at once on the page Managed from a file. A run that cannot be taken back is logged and stops no other. A server that was only slow can no longer finish a run that was taken back. What an administrator decided about a source or its trust in the meantime stays.

## What is locked

An app in the file belongs to the file as a whole: version, on and off, settings, secrets, servers, permissions, the connections and events it uses. No administrator and no other manager changes it. What people set for themselves stays open, and so do the connections other apps have to it.

## Two ways out

1. **Emergency.** An administrator switches the app off or withdraws a permission, a connection or an event, with a reason, or revokes the key. From then on no key changes this app, also not one of another manager and also not after the management ended, until an administrator hands it back. What was withdrawn needs `apps:approve` to come back. Other apps can still be changed. Removing the app does not lift this, and a permission withdrawn afterwards does not replace the stop of the whole app. What was withdrawn also stays withdrawn when somebody goes back to an earlier version.
2. **End of the management.** Everything stays as it is and is open again. The same manager takes the app or the source in again only after an administrator allowed it.

A source of a managed app that is not managed itself can always be distrusted; the question names the managed apps that come from it. When an administrator takes the trust in a signing key away, no key gives it back, only an administrator.

## What this does not do

- **Who holds a key cannot be seen.** A key that is handed to an AI agent, or stolen, is the manager. Keep it like a password, limit it to networks and apps, and give `apps:approve` only where nobody is to be asked.
- **Lists that an app keeps on its own admin page** are neither locked nor kept in the file: in Mail the aliases, the DKIM keys and the foreign mail server.
- **The tables of an app** are brought up to date just before the switch, in a step of their own, as on the page of the store. If the switch then fails, the earlier version goes on with the newer tables, as `compatible_from` of the package promises.
- **A server with 0.8.4 that is still running ignores every lock and every stop.** On it an administrator changes a managed app, and a stopped app can be switched on. Uninstalling an app there also deletes the lock of the app, and a trust taken away there is not remembered. Once it is stopped it does not start again on the newer database. Update every server before the first app is managed.
- **A restored backup knows only the stops made before it.** A stop made after the backup is lost with it. Every key ends with a restore, so set the stop again first and make the new key afterwards.
