# Apps from a file

A **manager**, for example `terraform-prod`, keeps apps, their settings and their sources as a file says. It signs in at `/manage/v1` with a key that an administrator makes. An administrator uses the pages as before; what a file manages is locked there.

## Keys

- Made by an administrator with a fresh confirmation, shown once, kept as a hash, valid for a year at most. A key can be limited to networks and to named apps.
- A key ends when it is revoked, when its maker is removed, disabled or no longer an administrator, and when a backup is restored.
- After ten wrong keys in a minute from one address, further wrong ones are told to wait. The right key always opens. Each wrong one leaves a line in the log with the address, without the key.

| Ability | Allows |
| --- | --- |
| `apps:read` | Reading the apps and planning |
| `apps:write` | Changing what an app already may do: a new version that asks for nothing more, settings, on and off, the same secret for the same address |
| `apps:approve` | Everything that lets an app do more: permissions, addresses, ports, servers and the own network, connections, events, public paths, functions for other apps, kinds of files, secrets for a new address, trust in a signing key |
| `sources:write` | Adding and moving sources. Only for keys that are not limited to named apps, as a source reaches every app |

`apps:write` together with `apps:approve` is nearly an administrator. No key deletes the data of an app, makes keys, touches sign-in or the trail, or reads content.

An app or a source that somebody set up by hand is taken over only by a key with the tick "may take over apps that are already set up".

## What is locked

An app in the file belongs to the file as a whole: version, on and off, settings, secrets, servers, permissions, the connections and events it uses. No administrator and no other manager changes it. What people set for themselves stays open, and so do the connections other apps have to it.

## Two ways out

1. **Emergency.** An administrator switches the app off or withdraws a permission, a connection or an event, with a reason, or revokes the key. From then on no key changes this app, also not one of another manager and also not after the management ended, until an administrator hands it back. What was withdrawn needs `apps:approve` to come back. Other apps can still be changed.
2. **End of the management.** Everything stays as it is and is open again. The same manager takes the app in again only after an administrator allowed it.

A source of a managed app that is not managed itself can always be distrusted; the question names the managed apps that come from it.

## What this does not do

- **Who holds a key cannot be seen.** A key that is handed to an AI agent, or stolen, is the manager. Keep it like a password, limit it to networks and apps, and give `apps:approve` only where nobody is to be asked.
- **Lists that an app keeps on its own admin page** are neither locked nor kept in the file: in Mail the aliases, the DKIM keys and the foreign mail server.
- **The tables of an app** are brought up to date just before the switch, in a step of their own, as on the page of the store. If the switch then fails, the earlier version goes on with the newer tables, as `compatible_from` of the package promises.
- **Servers before this version do not know the lock.** While old and new servers run side by side, an administrator on an old one could change a managed app. The step in the database says that all servers have to be new, so an earlier server that knows this rule does not start again beside it. One that is still running is not stopped by it: update all servers before the first app is managed.
