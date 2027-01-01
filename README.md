<h1 align="center">a.cloud</h1>

<p align="center">
  <strong>Your own cloud for files, mail and teamwork.</strong><br>
  a.cloud is open source and runs on your server. You install only the apps you need.
</p>

<p align="center">
  <a href="docs/install.md">Install</a> &nbsp; · &nbsp;
  <a href="https://a-cloud-dev.github.io/a.cloud/">Website and handbook</a> &nbsp; · &nbsp;
  <a href="https://github.com/a-cloud-dev/a.cloud/releases">Releases</a> &nbsp; · &nbsp;
  <a href="CONTRIBUTING.md">Take part</a>
</p>

<p align="center">
  <img src="docs/images/files.webp" alt="The files of a.cloud in the browser: folders and documents in a list, with a filter by name" width="960">
</p>

## What it does

- **Files:** upload, preview, share with people, groups or by link, and bring back what was deleted or changed.
- **Search:** one box for names, the words inside files, people and what your apps hold.
- **Sync:** the sync apps of Nextcloud and any WebDAV program [connect to it](docs/nextcloud-clients.md).
- **Safe sign-in:** a second factor, passkeys and [single sign-on](docs/sign-in.md).
- **Administration:** people, groups, [rules for who may do what](docs/permissions.md), a log of what happened, and backups.
- **Assistants:** AI agents connect through MCP, with a key a person makes and can take back.

a.cloud itself stays small. **Apps** come from the App Store in the administration: Calendar, Chat, Contacts, Documents, Forms, LaTeX, Mail, Office, Org chart, PDF, Photos, Projects, Whiteboard and Wiki. Each runs in a sandbox and gets only the rights an administrator allows. Their code is in [plugins](https://github.com/a-cloud-dev/plugins).

## Try it

On a Linux machine with Git and Docker with Compose 2.24.4 or newer:

<!-- x-release-please-start-version -->

```sh
git clone --depth 1 --branch v0.8.4 https://github.com/a-cloud-dev/a.cloud.git
cd a.cloud
deploy/setup.sh http://localhost:8080
docker compose -f deploy/compose.yml up -d
```

<!-- x-release-please-end -->

Open http://localhost:8080 on the same machine. The first page creates the first administrator.

For others to use it, with https, updates and backups: [installing, updating, saving and restoring](docs/install.md).

## Where it stands

a.cloud is young, before version 1.0. Try it with sample files and test your backups before you move a team.

- The sync apps for phones were checked against recorded requests, not yet on a real phone ([report](conformance/REPORT.md)).
- Several servers with different roles are a trial ([services](docs/services.md)).
- What is missing and what comes later is in the [roadmap](docs/ROADMAP.md).

## Take part

| You want to | Go to |
| --- | --- |
| Report a fault or an idea | [Issues](https://github.com/a-cloud-dev/a.cloud/issues) |
| Report a security fault | [Privately](https://github.com/a-cloud-dev/a.cloud/security/advisories/new), never in an issue |
| Change a.cloud | [`CONTRIBUTING.md`](CONTRIBUTING.md) and [working on a.cloud](docs/develop.md) |
| Write an app of your own | [The SDK and its guide](https://github.com/a-cloud-dev/sdk) |
| Read how it is built | [All documents](docs/README.md) |

## Licence

[AGPL-3.0-or-later](LICENSE), see also [`NOTICE`](NOTICE). The licences of foreign software are in [`THIRD-PARTY-LICENCES.txt`](THIRD-PARTY-LICENCES.txt).
