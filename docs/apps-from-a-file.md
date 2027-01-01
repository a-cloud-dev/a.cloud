# Apps from a file

*Available since a.cloud 0.8.5.*

A **manager**, for example `terraform-prod`, keeps apps, their settings and their sources as a file says. It signs in at `/manage/v1` with a key that an administrator makes. An administrator uses the pages as before; what a file manages is locked there.

## Keys

- Made by an administrator with a fresh confirmation, shown once, kept as a hash, valid for a year at most. A key can be limited to networks and to named apps.
- A key ends when it is revoked, when its maker is removed, disabled or no longer an administrator, and when a backup is restored.
- After ten wrong keys in a minute from one address, further wrong ones are told to wait. The right key always opens. Each wrong one leaves a line in the log with the address, without the key.

| Ability | Allows |
| --- | --- |
| `apps:read` | Reading which apps are installed, how they are set up and which settings they offer |
| `apps:write` | Planning, and changing what an app already may do: a new or an earlier version that may do nothing more than the running one, settings, on and off. A secret that is stored already with the same value and address needs nothing more |
| `apps:approve` | Everything that lets an app do more: permissions, addresses, ports, servers and the own network, connections, events, public paths, calls from outside, functions for other apps, tools for AI agents, kinds of files, every new value and every new address of a secret, trust in a signing key |
| `sources:write` | Adding, moving and trusting sources. A key without it may use a source that the file describes exactly as it stands; for every other one, also one that does not exist, it gets the same answer. Only for keys that are not limited to named apps, as a source reaches every app |
| `pools:write` | Making, changing and removing [pools of servers](#pools-of-servers-a-trial) and putting apps into them. A key without it may describe the pool its app is in exactly as it stands; for every other one, also one that does not exist, it gets the same answer. Only for keys that are not limited to named apps |

`apps:write` together with `apps:approve` is nearly an administrator. No key deletes the data of an app, makes keys, touches sign-in or the trail, or reads content.

An app or a source that somebody set up by hand is taken over only by a key with the tick "may take over apps that are already set up".

Keys are made and revoked under "Managed from a file" in the administration. The page also shows apps that were stopped and since removed, with the way to hand them back.

## The command line

The program `acloud` does this from any machine, also from a pipeline. It needs no database and no server beside it, only two variables:

| Variable | Holds |
| --- | --- |
| `ACLOUD_URL` | The address, such as `https://cloud.example.org`. Without `https://` it is refused, except for this machine |
| `ACLOUD_KEY` | The key. It is never shown and is no option, as options stay in the history of a shell |

| Command | Does |
| --- | --- |
| `acloud export > acloud.toml` | Writes the present state as a file. Secrets are named, never written |
| `acloud adopt chat --source official --pool talk` | Takes in apps, sources and pools that were set up by hand, without changing them |
| `acloud settings chat@0.4.0` | Lists the settings a version offers |
| `acloud plan` | Shows what would change, first everything that gives an app more rights, and changes nothing |
| `acloud apply` | Shows the plan and asks. Without a terminal it needs `--yes` or `--seen` |

```toml
manager = "home"
set = "main"

[sources.official]
name = "a.cloud"
url = "https://apps.example.org/index.json"
public_key = "the whole key, 64 characters"

[apps.mail]
version = "0.8.0"
permissions = ["config", "secrets", "servers"]
connections = ["contacts"]
settings = { days = 30 }
secrets.token = { env = "ACLOUD_SECRET_MAIL_TOKEN", host = "mail.example.org:993" }

[[apps.mail.servers]]
need = "incoming"
host = "mail.example.org"
port = 993
```

- `apply --yes` applies the plan it has just made. `apply --seen MARK` applies only the plan with this mark, for example the one somebody looked at in an earlier step. In both cases a change in between stops it, and the plan as it is now is shown with its new mark. The mark covers neither the values of the secrets nor the names of their variables: it only knows whether a value is new. Whoever may change the file or the variables between the two steps decides what is written.
- `plan` and `apply` take the name of the file as well, and `--remove` to take away apps that are missing in it.
- A secret comes from the variable that `env` names. **Its name must begin with `ACLOUD_SECRET_`.** Every other one is refused without being repeated in the message, so that a file from somebody else cannot send your key or another password to a server. The plan shows the variable beside each secret: `secret token from ACLOUD_SECRET_MAIL_TOKEN, sent only to mail.example.org:993`. A secret written into the file is refused. One with only its `host` stays as it is. With a port other than 443, `host` holds the port.
- Nothing is told by colour alone, and there is none without a terminal or with `NO_COLOR`.

| Code at the end | Means |
| --- | --- |
| 0 | Done, or nothing to do |
| 1 | Refused, or something in the file or the surroundings is wrong. The text says what |
| 2 | The command is written wrongly |
| 3 | Something would change. Only with `plan --check` |
| 4 | Try again with a new plan: another apply is running, something changed since the plan, too many wrong values for a secret, or a.cloud did not answer |

An apply that an administrator ended is refused with 1 and not with 4, so that no pipeline starts at once again what somebody stopped.

`acloud plan --json` writes the plan for programs, alone on the standard output. What was refused stands on the error output, as always.

| Field | Holds |
| --- | --- |
| `version` | The form of this answer, now 1. It rises when a field changes its meaning or goes; new fields may come without it |
| `seen` | The mark for `--seen` |
| `isChanging` | Whether anything would change |
| `pools` | Each pool of the file with `pool`, `mark` (none when it stays), the servers wanted before and after as `from` and `to`, and `running`: how many run now. `running` is not covered by the mark for `--seen` |
| `sources` | Each new, moved or newly trusted source with `mark`, `url`, `publicKey` and `isNewlyTrusted` |
| `apps` | Each app with its `source` (empty when none is recorded), `action` (`install`, `update`, `change`, `remove`, `nothing`), `from`, `to`, `changes` and `notes` |
| `changes` | `mark` (`add`, `change`, `remove`), `part` (`permission`, `connection`, `event`, `server`, `secret`, `setting`, `itself`, `switch`, `pool`), `name`, the sentence `says`, and `widens` when the app may do more afterwards |

## Plan and apply

1. `GET /manage/v1/state?set=main` gives the present state in the form of the file, `GET /manage/v1/apps/{id}/settings` the settings an app offers. Values of secrets are never given out.
2. `POST /manage/v1/plan` says what would change and changes nothing. It checks names, kinds and limits against the signed package of exactly the wanted version and lists every mistake at once. When the version changes it names dropped, renamed and newly required settings.
3. `POST /manage/v1/apply` carries out exactly the plan whose `seen` it is given. If anything changed since, it answers 409 with the code `changed` and does nothing.

Of the refusals with 409, only `busy` and `changed` mean "try again". With every other code the same request is refused again until something else changes. That includes the three about the author of an app:

| Code | Means |
| --- | --- |
| `other_author` | The wanted version is not by the author of the installed app |
| `former_author` | It is signed with a former key of the author. Wait for a new version |
| `left_by_other_author` | The app was removed, its data is still here, and the wanted version is not by the author of that app |

- All apps of the file switch together or none does. New sources are saved just before that, in a step of their own. When the change fails, the source and the trust this run brought are taken back; if that is not possible, the answer says so.
- An app that was set up by hand is taken in first with `POST /manage/v1/adopt`.
- An app missing from the file stays, and the plan says so. With `remove` it is taken away; its data stays.
- An installed app only gets versions from the source it came from. When an app has no recorded source and more than one source lists it, in whatever version, the file must name one with `source`. The plan shows the source of every app.
- Only the permissions, connections and events named in the file are given.
- A secret that belongs to a server is forgotten with this server. The plan names each one. A server that leaves the own network keeps its secret.
- A key for some apps gets the same 403 for every other app, installed or not. It is not told which other apps offer something.
- A new source is shown with its public key. An access inside its address is never given out; it stays when the file holds the address without it.
- A wrong file is answered with the place of the mistake, never with the value.
- `plan` gets the values of the secrets as well, over the same connection. They are compared with the stored ones, never logged and never in an answer. The same value for the same address writes nothing. A new one stands under "More rights" as `secret token: new value`, counts as a change and needs `apps:approve`: with it a key could forge signatures or send data into another account.
- The mark covers whether a value is new, not which one it is. If somebody puts a second new value into the variable between `plan` and `apply --seen`, the second one is written.
- A key without `apps:approve` cannot use `plan` to find out a stored secret by guessing. After ten wrong values for one secret of an app, all such keys of this manager get 429 with the code `throttled` for up to an hour, also for the right value, and the audit log tells it once. The stored value itself is never counted. Whoever plans a new value again and again with such a key reaches this limit too; let a key with `apps:approve` write it.
- When a source or a package cannot be read, only a key with `sources:write` is told why. Others get the name of the source. The same key is told when an entry of a source was passed over, for example a change of an author's key that is not valid.
- `most`, a share of a server for one app, is refused. Give the app a pool instead.

Each run is noted in the database. When its server dies half way, another server takes back what the run brought, about 40 seconds later, and the next plan of the set says so. Until then a second apply of the set is refused with `busy`; an administrator can end it at once on the page Managed from a file. A run that cannot be taken back is logged and stops no other. A server that was only slow can no longer finish a run that was taken back. What an administrator decided about a source or its trust in the meantime stays.

## Pools of servers: a trial

What a pool does stands in [Services](services.md#pools-named-apps-on-named-servers-a-trial). In the file:

```toml
[pools.talk]
servers = 3

[apps.chat]
version = "0.4.0"
pool = "talk"
```

- `servers` is how many you want, from 1 to 100. **a.cloud starts none.** Start them yourself with `ACLOUD_POOL=talk`; `plan` says how many run, and `apply` ends with the pools that lack some.
- `plan` refuses more servers than the database accepts connections for, and a pool that does not exist. The servers that run count with the connections they report, also those in no pool or beyond the wanted number; each missing one counts as much as the server that answers.
- An app that comes into a pool stands under "More rights", because it may use all of those servers. It gets no new permission and needs no `apps:approve`, only `pools:write` and `apps:write`.
- An app without `pool` works on the general servers. If it is in a pool and the key lacks `pools:write`, it stays there and the plan says so.
- A pool that is missing in the file stays, and the plan says so. With `--remove` it goes. If an app that the file does not manage works in it, `plan` refuses and names the app: take it out first.
- `acloud export` writes every pool for a key with `pools:write`, for others only the pools of the apps they see. No other app in such a pool is named.
- A pool in the file is locked like an app: nobody else changes it or puts apps into it. Taking an app out of it stays open to whoever may change that app; through a file this needs `pools:write` too. When an administrator ends the management, the pool is listed under "Managed from a file" until it is allowed again.

## What is locked

An app in the file belongs to the file as a whole: version, on and off, settings, secrets, servers, permissions, the connections and events it uses. No administrator and no other manager changes it. What people set for themselves stays open, and so do the connections other apps have to it.

## Two ways out

The page of a managed app says "Managed by" with the name of the manager. Its settings, servers, keys and versions stand there as text without fields. Which app opens a kind of file by itself stays a choice made there, as it is a choice between apps. Both ways out are on the same page:

1. **Emergency.** An administrator switches the app off or withdraws a permission, a connection or an event, with a reason, or revokes the key. From then on no key changes this app, also not one of another manager and also not after the management ended, until an administrator hands it back. What was withdrawn needs `apps:approve` to come back. Other apps can still be changed. Removing the app does not lift this, and a permission withdrawn afterwards does not replace the stop of the whole app. What was withdrawn also stays withdrawn when somebody goes back to an earlier version.
2. **End of the management.** Everything stays as it is and is open again. The same manager takes the app or the source in again only after an administrator allowed it.

A source of a managed app that is not managed itself can always be distrusted; the question names the managed apps that come from it. When an administrator takes the trust in a signing key away, no key gives it back, only an administrator.

## What this does not do

- **Who holds a key cannot be seen.** A key that is handed to an AI agent, or stolen, is the manager. Keep it like a password, limit it to networks and apps, and give `apps:approve` only where nobody is to be asked.
- **Lists that an app keeps on its own admin page** are neither locked nor kept in the file: in Mail the aliases, the DKIM keys and the foreign mail server.
- **The tables of an app** are brought up to date just before the switch, in a step of their own, as on the page of the store. If the switch then fails, the earlier version goes on with the newer tables, as `compatible_from` of the package promises.
- **A server with 0.8.4 that is still running ignores every lock and every stop.** On it an administrator changes a managed app, and a stopped app can be switched on. Uninstalling an app there also deletes the lock of the app, and a trust taken away there is not remembered. Once it is stopped it does not start again on the newer database. Update every server before the first app is managed.
- **A restored backup knows only the stops made before it.** A stop made after the backup is lost with it. Every key ends with a restore, so set the stop again first and make the new key afterwards.
