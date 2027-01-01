# The proof with several servers

`cargo xtask cluster` starts up to five servers with one PostgreSQL, one S3 store and Traefik on this machine, fills them with made-up people and says yes or no. Everything is in `bench/cluster`; keys and the password of the made-up people are made on the first run and lie in `bench/cluster/.run/env`. It downloads nothing and names the images that are missing.

```sh
cargo xtask cluster up --servers 4
cargo xtask cluster check all
cargo xtask cluster measure growth --people 800 --seconds 60
cargo xtask cluster down
```

`up` gives the version of this checkout, `--version` another one. `down` deletes the made-up data.

## Images

| Image | Packed, arm64 | Licence |
| --- | --- | --- |
| `ghcr.io/a-cloud-dev/a.cloud` in the new version, and 0.8.3 for the update | 93 MB each | ours |
| `ghcr.io/a-cloud-dev/a.cloud-db` in the new version | 118 MB | PostgreSQL licence and ours |
| `dxflrs/garage:v2.6.0` | 27 MB | AGPL-3.0 |
| `traefik:v3.6` | 50 MB | MIT |

## State

On 30 December 2026 this proof found ten things that break with several servers, among them an earlier server that could not start on a newer database, page files of the other version, a password rule that counted only after a restart, and requests lost while a server came or went. All ten are changed in the code, each with a test. The proof itself has not run since: it needs images of the version that holds the changes. Until it says yes, several servers stay a trial. The part `update` is for versions after 0.8.4: that one cannot restart on a newer database, so the step from it stops all servers once (`services.md`).

## Checks

`cluster check <name>` runs one, `all` runs every one but `update`.

| Name | Yes means |
| --- | --- |
| `jobs`, `jobs-dead-server` | 120 letters arrive exactly once, also when a server is killed in the middle |
| `changes` | every file and message that was confirmed is there once after a server was killed |
| `upload` | an upload in pieces goes on at another server when the first one dies |
| `sharing`, `suspension`, `sessions` | a right, a person and a sign-in are gone on every server within 4 s |
| `cut` | a server without a line to the database refuses within 4 s and serves again afterwards |
| `password-rule` | a stricter rule counts on every server |
| `news`, `rooms` | open pages on different servers hear of each other within 4 s |
| `page-files`, `search` | every server has the page files of the others and finds what they stored |
| `join`, `leave` | no request fails while a server comes or goes |

The update needs a database of its own and may fail. It names each thing that breaks:

```sh
cargo xtask cluster down
cargo xtask cluster up --servers 3 --version 0.8.3 --next 0.8.4
cargo xtask cluster check update
```

## Measurements

| `cluster measure` | Wanted |
| --- | --- |
| `growth` | 2 servers carry at least 1.6 times as much as one, 4 at least 2.5 times, at p95 of 500 ms at most and fewer than 0.1 % faults |
| `limits` | names what is full first: refused requests, processor, memory, connections or waiting jobs |
| `quiet` | Mail at most 25 % slower while Chat is stormed. Compares today with a server of its own for Chat. Pools have not been tried with containers, shares are not built, and in the second way every server still does the jobs of Chat |
| `cost` | memory of each server and at most 160 connections with five |
| `edge` | round trips and time of five pages with 0, 10, 30 and 80 ms to the database; a page within 1 s at 30 ms |

## What the numbers are worth

The checks are honest on one machine. The measurements are not, when the servers, the database and the load tool share its cores: `growth` then shows too little and `quiet` too much. `edge` with one person and the number of round trips are good everywhere. All containers on one machine share a clock, so wrong clocks are not tested.

For real numbers: four machines with 4 cores and 8 GB for the servers, one with 8 cores, 32 GB and a fast disk for PostgreSQL, one with 4 cores for S3 and Traefik, one with 8 cores for the load tool, in one network. The setup would have to be split over them first. On Linux the relay needs `RELAY_BIND=172.31.240.1` in `bench/cluster/.run/env`.
