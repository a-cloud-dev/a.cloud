---
description: How a.cloud protects itself from harmful files, and which Linux kernel that needs.
---
# Previews and harmful files

Thumbnails of PDF, text and Markdown files are made by a separate process, `acloud-render`, that gets the file on its standard input, has CPU, memory and core-dump limits, and a 15 second timeout. The same holds for the text extractor, `acloud-extract`, and for `acloud-compile`, which prepares apps.

On Linux the child also shuts itself in before it reads a byte: it sets its limit of open files to zero, so that on every kernel it can open neither a socket nor a file any more, and it applies the newest rules of Landlock the kernel knows. What a child that was taken over through a harmful file could still do depends on the kernel:

| Kernel | For example | A child that was taken over could still |
| --- | --- | --- |
| 6.12 or newer, recommended | Debian 13 | change permissions and dates of files of the server |
| 6.2 to 6.11 | Ubuntu 24.04 with its first kernel | also send signals to the server and so end it |
| 5.13 to 6.1 | Debian 12, Ubuntu 22.04 | also empty files of the server, without reading them |
| older, or without Landlock | Docker Desktop | the child refuses to run |

The server says in its log at the start and under **Admin**, **Health** which protection its kernel lacks. Landlock needs `CONFIG_SECURITY_LANDLOCK` and `landlock` in the active security modules (`lsm=` on the kernel command line, or the default list of your distribution).

## Without Landlock

Without it there are no previews and no search inside PDF and Office files, unless you set `ACLOUD_ALLOW_UNCONFINED=1` in `deploy/.env`. The child then still opens no socket and no file, but if it is taken over it can delete, rename and empty every file of the server, end the server, and where the system lets processes of one user look into each other, read its memory with all keys. Use it only where nobody uploads files you do not trust. With Landlock in the kernel the setting changes nothing.
