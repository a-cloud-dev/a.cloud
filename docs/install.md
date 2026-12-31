# Installing, updating, saving and restoring

Everything runs in two containers: a.cloud and its PostgreSQL. All commands below are run in the folder of a.cloud, the one `git clone` makes.

## What you need

- A Linux server with Git and Docker with Compose 2.24.4 or newer, for amd64 or arm64.
- 2 GB of memory and two processors for the default settings. With one processor write `ACLOUD_CPUS=1` and `DB_CPUS=1` into `deploy/.env`, Docker refuses to start otherwise.
- For previews and for search inside PDF and Office files: a kernel with Landlock, 5.13 or newer. **Recommended is 6.12 or newer**, for example Debian 13. On older ones a harmful file that takes over the program for previews could end the server (before 6.12) or empty stored files (before 6.2, for example Debian 12 and Ubuntu 22.04). The page System health says what your kernel lacks. `ACLOUD_ALLOW_UNCONFINED=1` makes previews without Landlock and gives up the protection of the server: such a file could then delete stored files and take over the server. More under [previews and harmful files](previews.md).

## Install

### On one machine, to have a look

<!-- x-release-please-start-version -->

```sh
git clone --depth 1 --branch v0.8.4 https://github.com/a-cloud-dev/a.cloud.git
cd a.cloud
deploy/setup.sh http://localhost:8080
docker compose -f deploy/compose.yml up -d
docker compose -f deploy/compose.yml ps
```

<!-- x-release-please-end -->

When `ps` shows both containers as healthy, open http://localhost:8080 on the same machine. The first page creates the first administrator, so open it before you let others in. The command line does the same and asks for the password:

```sh
docker compose -f deploy/compose.yml exec acloud /app/acloud user:create admin --admin
```

`setup.sh` writes `deploy/.env` with the address, a new database password and `APP_KEY`, the key that seals secrets in the database. It never changes a value that is already there. **Keep a copy of `deploy/.env` in a safe place away from the server.** Without `APP_KEY` no backup can be restored.

Docker takes both images in the version of the files you cloned. `pull` alone never brings another version.

### Behind Traefik, for others to use

You need Traefik 3 in Docker on the same machine, with an entry point for https and a certificate resolver, and a DNS name that points to the machine.

<!-- x-release-please-start-version -->

```sh
git clone --depth 1 --branch v0.8.4 https://github.com/a-cloud-dev/a.cloud.git
cd a.cloud
deploy/setup.sh https://cloud.example.org
docker compose -f deploy/compose.yml -f deploy/compose.traefik.yml up -d --wait
docker compose -f deploy/compose.yml -f deploy/compose.traefik.yml exec acloud \
  /app/acloud user:create admin --admin
docker network connect acloud-edge <name of the Traefik container>
```

<!-- x-release-please-end -->

Give the address without a path and without a slash at the end. Keep the order: `user:create` asks for the password of the first administrator, and only `docker network connect` lets others reach a.cloud. Without an administrator, whoever opens the page first becomes one.

Browsers then use only https for this name and all names below it, such as `app.cloud.example.org`, and remember that for a year. Choose a name with nothing below it that still needs plain http.

`docker network connect` lasts until the Traefik container is made anew. To keep it, add the network to the Compose file of Traefik:

```yaml
services:
  traefik:
    networks: [default, acloud-edge]
networks:
  acloud-edge:
    external: true
```

Only Traefik may join this network: a.cloud believes the client addresses that come from it.

Traefik ends long transfers unless its own configuration allows them. `0s` means no limit:

```yaml
entryPoints:
  websecure:
    transport:
      respondingTimeouts:
        readTimeout: 0s
        writeTimeout: 0s
        idleTimeout: 180s
```

If your Traefik uses other names, set these in `deploy/.env` before the first start:

| Setting | Without it | Meaning |
| --- | --- | --- |
| `TRAEFIK_ENTRYPOINT` | `websecure` | the entry point for https |
| `TRAEFIK_CERTRESOLVER` | `letsencrypt` | the certificate resolver |
| `ACLOUD_EDGE_NETWORK` | `acloud-edge` | the network between Traefik and a.cloud |
| `ACLOUD_EDGE_SUBNET` | `172.31.250.0/24` | its addresses, change them if they are taken |

**From a first look to a public address:** change both `APP_URL` and `ACLOUD_HOST` in `deploy/.env` by hand, `setup.sh` does not change them, and start with both files as above. Sync apps connected before have to sign in again.

**Another reverse proxy:** use `deploy/compose.yml` alone. It listens on `127.0.0.1:8080` only (`HTTP_PORT` changes the port). Set `TRUSTED_PROXIES` to the address a.cloud sees your proxy come from, never to a whole private range, and pass on the host name and `X-Forwarded-For`. A header that names a network zone (`x-acloud-zone`) counts only with `ACLOUD_TRUST_ZONE_HEADER=true` and when it comes from `TRUSTED_PROXIES`, and your proxy has to set or remove it itself.

### Try the installation behind Traefik on one machine

`deploy/compose.demo.yml` brings a Traefik of its own with a self-signed certificate. It is not for production:

```sh
docker compose -p acloud-demo --env-file deploy/.env --env-file deploy/demo.env \
  -f deploy/compose.yml -f deploy/compose.traefik.yml -f deploy/compose.demo.yml up -d
```

Then open `https://acloud.localhost:8443` and accept the warning about the certificate.

### If it does not start

```sh
docker compose -f deploy/compose.yml logs --tail 50 acloud db
```

a.cloud names every setting it cannot use.

## Apps and memory

Measured with 7 apps, 2 processors and 1 GB on one machine of ours: a.cloud keeps about 29 MB of its own memory at rest and starts in 1.6 to 1.9 seconds. Right after installing the apps it holds 52 MB, and 42 MB from the first minute on. The very first start translates the apps, about 19 seconds, and keeps the result on disk, about 50 MB.

Running apps together get half of `ACLOUD_MEMORY`, at least 256 MB and at most 1 GB; one app gets a quarter of that. An app that wants more is refused and a.cloud goes on. The other half is for a.cloud itself, uploads and previews. With less than 512 MB that half is no longer guaranteed.

## The two database logins

a.cloud uses the login in `DATABASE_URL` to install, migrate, back up and restore. For everything else it creates a second login that may only read and change rows of its own tables and cannot reach the tables of apps. Its password comes from `APP_KEY`, so there is nothing to set. This needs a database superuser, as in `deploy/compose.yml`. With a plain login a.cloud starts, says once that the second login is missing, and apps cannot store data. All processes on one database need the same `APP_KEY`: one with another key is refused while a.cloud runs.

## Settings

All of them go into `deploy/.env`; run the `up -d` command again afterwards.

| Setting | Without it | Meaning |
| --- | --- | --- |
| `APP_URL` | from `setup.sh` | the public address; links and sign-in depend on it |
| `APP_KEY` | from `setup.sh` | the main key; change it only [as described here](#change-the-main-key) |
| `APP_PREVIOUS_KEYS` | none | the old main key while it is being changed |
| `ACLOUD_VERSION` | the version you cloned | version of both images; leave it out |
| `HTTP_PORT` | `8080` | port on `127.0.0.1`; not used with Traefik |
| `PRODUCT_NAME` | `a.cloud` | the name people see |
| `ACLOUD_MEMORY`, `DB_MEMORY` | `1g` each | memory limits; the database adapts to its own ([more](database-image.md)) |
| `ACLOUD_CPUS`, `DB_CPUS` | `2` each | processor limits |
| `READ_APP_STORE` | `true` | the server reads the App Store at the start and every hour; `false` for a server without internet, an administrator can still read it by hand |
| `DB_MAX_CONNECTIONS` | `12` | database connections of a.cloud for requests and jobs ([all of them](services.md#connections-to-the-database)) |
| `TRUSTED_PROXIES` | nobody | see above; the Traefik file sets it |
| `TRANSFERS_PER_ACCOUNT`, `TRANSFERS_PER_ADDRESS` | `32`, `64` | how many uploads and downloads of one person, or of one address without a login, run at once |
| `SOURCE_URL` | this repository | if you run a changed version, the address of its source code, as the AGPL asks |

## Change the main key

`APP_KEY` seals the passwords and keys a.cloud stores: those of apps, single sign-on, outgoing mail, the assistant and two-factor sign-in. Change it when somebody may have seen `deploy/.env`, or when your rules ask for it. a.cloud is away for a short while, and nobody has to enter a stored password again.

With Traefik, add `-f deploy/compose.traefik.yml` to every `docker compose` command here, as at the installation.

1. Make a [backup](#save) and keep a copy of the old `deploy/.env` with it: older backups open only with the old key.
2. Stop every server that uses the database, make the new key and start. The start seals every stored secret with the new key, all of them or none.

   ```sh
   docker compose -f deploy/compose.yml stop acloud
   deploy/setup.sh new-key
   docker compose -f deploy/compose.yml up -d
   ```

3. Forget the old key. The script first checks that every stored secret opens with the new one, and otherwise keeps the old one and says how many do not.

   ```sh
   deploy/setup.sh forget-old-key
   docker compose -f deploy/compose.yml up -d
   ```

Without `setup.sh`, or with a database of your own that `deploy/compose.yml` does not name, set `APP_KEY` and `APP_PREVIOUS_KEYS` yourself, the same on every server, and run `key:check` before you remove the old key. With a plain database login a.cloud cannot notice a server that still uses the old key, so make sure that none runs.

**If somebody has seen `deploy/.env`**, the main key is not enough:

- They also know `POSTGRES_PASSWORD`. Set a new one with `docker compose -f deploy/compose.yml exec db psql -U acloud -c '\password acloud'`, write the same into `deploy/.env` and run `up -d` again. Use only letters and digits, for example from `openssl rand -hex 24`.
- They may have a copy of the database. Then change the stored passwords themselves too, at the services they belong to.
- Changing the key signs nobody out. End the sessions of people in the administration under Users.

## Send mail

The server sends no mail on its own. Under **Admin**, **Outgoing mail** an administrator enters an existing mail server, for example Amazon SES, Brevo or the one of the organisation. Apps send invitations and messages through it.

## Network zones

On the page Network, an app can be kept to a network. a.cloud recognises a network by its address range, or by the zone header of a trusted proxy; without either, nothing can be kept to one. If nobody can reach the administration any more, lift every restriction on the console:

```sh
docker compose -f deploy/compose.yml run --rm -T acloud network:open
```

## Save

A backup is a folder with the whole database and every file. a.cloud keeps running meanwhile, and every file is checked while it is copied.

```sh
sudo install -d -m 0700 -o 65532 -g 65532 /srv/acloud-backups
docker compose -f deploy/compose.yml run --rm -v /srv/acloud-backups:/backups acloud \
  backup:create /backups/$(date +%Y-%m-%d-%H%M)
```

This is right with Traefik too: leave its file out here, so that no request is sent to the container that only makes the backup.

- The backup holds password hashes and all files. Copy it to another machine, encrypted.
- `APP_KEY` is not in it. It is in `deploy/.env`.
- Make it with the version that is running. A newer version refuses, because it would first have to change the database.
- Every backup needs a new folder and is complete by itself. Old ones are not deleted for you.
- If you copy the data volume itself as well, leave out `ready-apps`: a.cloud makes that folder anew.
- To make a second a.cloud, restore a backup. A raw copy of the database on the same PostgreSQL server shares the logins of the apps with its original, and removing the data of an app in one takes them from the other.

Every night with cron (`sudo crontab -e`, with the path of your a.cloud folder):

```cron
15 2 * * * cd /opt/a.cloud && docker compose -f deploy/compose.yml run --rm -T -v /srv/acloud-backups:/backups acloud backup:create /backups/$(date +\%Y-\%m-\%d-\%H\%M) >> /var/log/acloud-backup.log 2>&1
```

## Update

Read the [release notes](releases) first and make a backup. An update changes the database when it starts, and there is no way back except the backup.

Put the version you want in the place of `<new version>`, for example the newest one in the release notes with a `v` before it:

```sh
git fetch --depth 1 origin tag <new version>
git checkout <new version>
```

If `deploy/.env` has a line `ACLOUD_VERSION`, delete it: it would hold you at the old version. Then:

```sh
docker compose -f deploy/compose.yml pull
docker compose -f deploy/compose.yml up -d
docker compose -f deploy/compose.yml ps
```

With Traefik add `-f deploy/compose.traefik.yml` after `deploy/compose.yml` in all three.

**With several servers** the proxy in front has to ask each one for `/up` every 2 seconds, and a server needs up to 40 seconds to stop. With a proxy configuration of your own, enter both before the update: [Updating several servers](services.md#updating-several-servers) has an example. One server alone needs nothing new.

> [!WARNING]
> A database from before 0.7 cannot be updated: a.cloud does not start on it and changes nothing in it. The [notes for 0.7](releases/0.7.md) say what to do.

## Restore

A backup can only be restored into an empty a.cloud **of the version that made it**, with the old `APP_KEY`. Keys of managers, with which apps are kept from a file, end with the restore, so that a revoked key does not come back: make new ones afterwards.

1. On the new machine clone that version as under Install, but put the saved `deploy/.env` in its place instead of running `setup.sh`.
2. Copy the backup to `/srv/acloud-backups`, readable for the user 65532: `sudo chown -R 65532:65532 /srv/acloud-backups`.
3. Restore before a.cloud starts for the first time:

```sh
docker compose -f deploy/compose.yml up -d db
docker compose -f deploy/compose.yml run --rm -v /srv/acloud-backups:/backups:ro acloud \
  backup:restore /backups/2026-12-26-0215
```

4. When it says `Restored`, start with the same `up -d` command as at the installation.

The restore first compares the version, `APP_KEY` and the checksums of all tables, those of the apps too. The content of files is compared while it is copied, which can take long, and only then the tables are written: those of a.cloud, then those of the apps. It says why it stops. After a failure do not start a.cloud on what is there: remove it with `down --volumes` as below, mend the cause and begin again with step 3.

**On the same machine**, for example to go back after an update, the present data has to go first. This deletes the database and all files of this a.cloud for good, so check that the backup is complete and copied elsewhere:

```sh
docker compose -f deploy/compose.yml down --volumes
```

Then check out the old version, delete a line `ACLOUD_VERSION` in `deploy/.env` and go on with step 3.
