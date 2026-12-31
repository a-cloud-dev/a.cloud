# Documents

## Run it

- [Install](install.md): install, update, back up and restore.
- [Services](services.md): which containers there are, several servers, database connections.
- [Previews and harmful files](previews.md): what protects the server, and which kernel it needs.
- [Database image](database-image.md): the PostgreSQL image and how it tunes itself.
- [Search embeddings](../deploy/embed.md): the optional service for meaning search.
- [Nextcloud clients](nextcloud-clients.md): connecting the sync apps and WebDAV programs.
- [Sign-in providers](sign-in.md): single sign-on with OpenID Connect.
- [Release notes](releases): what each version changed and its known limits.

## Use it

- [Files](use/files.md): putting files in, finding them and getting them back.
- [Sharing](use/sharing.md), [search](use/search.md) and [notifications](use/notifications.md).
- [Profile](use/profile.md), [safety of the account](use/security.md), [phones and computers](use/devices.md).
- The apps: [Calendar](use/calendar.md), [Chat](use/chat.md), [Contacts](use/contacts.md), [Mail](use/mail.md), [Office](use/office.md), [PDF](use/pdf.md), [Projects](use/projects.md), [Wiki](use/wiki.md).
- [Start page](home.md): what Home shows.
- [Roadmap](ROADMAP.md): what is missing and what comes later.

## Administer it

- [Permissions](permissions.md): people, groups, rules and finding out why.
- [Search](search-settings.md): search by meaning.

## How it is built

- [Working on a.cloud](develop.md): commands, own images, licences of foreign software.
- [How permissions are decided](iam.md): roles, rules and the order in which they count.
- [How the search works](search.md): what is searched, who sees what, and the operators.
- [Files](core/files.md): the crate behind folders, shares, uploads and content.
- [Interface](ui.md): the components and rules of the web interface.
- [Core boundary](platform-2/core-boundary.md): what belongs in the core and what is an app.
- [Platform architecture](platform-2/architecture.md): how apps run and call each other.
- [Component binding graph](platform-component-activation.md): installing, activating and revoking apps.
- [Access to app resources](platform-2/access.md): shares and rights on what apps keep.
- [Fast calls](platform-2/fast-calls.md): how rights are checked in memory and withdrawn within 4 seconds.
- [Ready-made apps](platform-2/ready-apps.md): compiling apps once and loading the code safely.
- [Repositories](platform-2/repositories.md): the core, the SDK, the apps and the registry.
- [Checks before a merge](ci.md): the checks, where they run, and how a release is made.
- [The proof with several servers](cluster-proof.md): a.cloud with up to five servers on one machine.

## Extend it

- [Own app registry](plugin-registry.md): publish apps and trust them on a server.
- [Platform capabilities](platform-2/capabilities.md): what an app may ask the platform for.
- [Interfaces](platform-2/interfaces/README.md): the WIT contracts and how they behave.
- [Pages of apps](platform-2/pages.md): pages, surfaces, live rooms and opening files.
- [Permanent parts](platform-2/service-interface.md): ports, workers, connections to other servers, offered interfaces.
- [Apps from a file](apps-from-a-file.md): keys for managers, what is locked and the two ways out.
- [Webhooks and servers](platform-2/outside.md): outside services that report to an app, servers it may call.
- The guide for writing an app is in [a-cloud-dev/sdk](https://github.com/a-cloud-dev/sdk).

## Records of decisions

- [Platform decisions](platform-2/decisions.md): runtime, broker, placement, vendored code.

## Lists that checks read

- [Feature map](feature-map.toml): every feature and the test that proves it.
- [Nextcloud compatibility](nextcloud-compat.toml): behaviour that follows the Nextcloud source.
- [Quality targets](quality-targets.toml): the numbers to meet.
- [App logic](app-logic.toml): app terms still allowed in the core.
- [Web hooks](web-hooks.toml): the hooks of the web interface.

## Outside this folder

- [Conformance report](../conformance/REPORT.md) and [phone checklist](../conformance/PHONE_CHECKLIST.md) (German): tests with real Nextcloud clients.
