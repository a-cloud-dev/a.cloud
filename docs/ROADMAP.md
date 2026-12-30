# Roadmap

## What is not there

- Old versions and the trash are kept until somebody deletes them. Nothing empties them by itself.
- The sync apps of Nextcloud cannot show or restore old versions; the web page can.
- No LDAP: directories connect through an identity provider.
- Previews and search inside files stop at 64 MB per file.
- The members of a group are not told when something is shared with the group.

Everything a person would call an app comes from the store, and its source is in [plugins](https://github.com/a-cloud-dev/plugins).

## Later

- Confirming an address by a mailed link. The server can send messages, the link is not built; until then an administrator confirms it in the user list.
- Notices for groups and team folders: when a group is given a file or a team folder, each member is told once, not the one who shares and not who has it already.
- Sign-in: keeping the count of failed attempts when an app password succeeds; one answer under single sign-on only, whether or not the password was right; unlinking single sign-on only while another way to sign in remains.
- The live stream of changes: its clock after the computer was suspended.
- Apps give the words of a file, so that `crates/extract` can go. An app names the kinds of files it reads, the server calls it once per content with limits for time, memory and length, and keeps the words. It takes the place of `Documents` behind the trait `Reader` in `crates/core/src/sources/words.rs`. Without the app a file is found by its name.
