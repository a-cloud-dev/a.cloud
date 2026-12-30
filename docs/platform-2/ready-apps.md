# Ready-made apps

An app arrives as WebAssembly and is compiled to machine code before it runs. The server does this once per app, stores the result and maps the file at the next start. This saves the time and the memory of compiling.

Loading compiled code needs the only `unsafe` call of the workspace, `Component::deserialize_file` in `crates/runtime/src/ready/map.rs`. wasmtime does not examine such a file: whoever decides its content runs code with the rights of the server. `cargo xtask verify` (`unsafe-code`) fails on any other place, on any other content of that block, and on `include!` or `#[path]` in this crate, which could bring in code from files the check does not read.

## Before an app may run

Installing an app and its page in the store examine it first: which interfaces it uses and offers, and whether it is allowed at all. `acloud-compile describe` does this in the same confined child. Only names come back, no code, and the memory ends with the child. Nothing is compiled for it: every module of the app is validated as it is, then wasmtime reads the interfaces from a copy in which each function only traps. An app is compiled once, when it first runs.

- The offer in the store and the install that follows examine a package once: the server remembers what the last 32 packages use and offer, by the digest of the package and the key that signed it. Signature, digest and listing are checked every time.
- The child runs the same `inspect` as the server and refuses for the same reasons.
- Components nested more than 32 deep are refused.
- An app that crashes the child, makes it answer too much or needs more than 60 seconds of processor time is refused. It is not tried again inside the server. When two minutes pass on the clock first, the server is too busy: the answer is "try again later", nothing is held against the app.
- When the child is missing or cannot confine itself, the server examines the app itself, with a warning in the log.
- When the app is loaded, the server checks the interfaces of the code itself once more.

Unpacking the package stays in the server. `zstd` takes about 4.5 MB for it from the C library, which would keep one such block per thread. `MALLOC_MMAP_THRESHOLD_` in `deploy/Dockerfile` makes it give them back at once, as `MIMALLOC_PURGE_DELAY` does for the rest of the server.

## How a file is made and used

1. `acloud-compile` compiles the app in a child process: confined like the renderer and the extractor, with 4 GiB of address space, 400 seconds of processor time over all threads, ten minutes on the clock, no files and no network. The app comes in through its input, the code goes out through its output. The memory of compiling ends with the child.
2. The server writes the code to `DATA_DIR/ready-apps`, under a temporary name first and then renamed. The folder has mode 0700, the files 0600. The name holds the hash of the app, the engine and a short mark of the key. The mark is derived from the key and says nothing about it.
3. In front of the code stands a MAC: BLAKE3 with a key derived from the app key for this purpose alone, over a format mark, the engine, the hash of the package, the length and the code. The engine value covers the wasmtime version, the target, the processor features and all settings that change the code.
4. To load an app the server copies the file into a nameless file and computes the MAC of the bytes it copies. The copy must really have no name; on file systems that keep one, such as NFS, nothing is stored. Only when the MAC is right, compared in constant time, is that copy mapped. Changing or swapping the stored file afterwards has no effect.

| Case | What happens |
| --- | --- |
| File missing | Compiled and stored |
| File changed, cut off, unreadable, not a plain file, or made for another app or engine under this name | Deleted, compiled anew, a warning in the log. If it cannot be deleted, only this app is compiled in the server |
| Another app key | All apps are compiled anew under other names; the old files go when unused |
| The engine refuses the code although the MAC is right | The file is deleted and this app is compiled in the server, a warning in the log, "Attention" on the health page; other apps are not affected, and the next start tries again |
| No room within the limit | This app is compiled in the server, a warning in the log, "Attention" on the health page |
| Folder not writable or a link, mounted `noexec`, disk full, no nameless files | Apps are compiled in the server until the next start, one warning in the log, "Attention" on the health page |
| The child is missing, cannot confine itself or belongs to another version | This app is compiled in the server; the first time a warning in the log, "Attention" on the health page |
| The system ends the child because memory runs out | The child goes before the server (`oom_score_adj` 1000). The app is tried again; after the third time it is refused, because it needs more memory than this server has free. Whoever installs it reads that reason |
| The child cannot be started now, or its pipe breaks | Nothing is held against the app, it is tried again. The server never compiles it itself |
| The app ends the child, needs more memory or processor time than allowed, or is not valid | The app is refused with the reason, and it is not tried again for ten minutes, the second time for an hour, the third time until a new version comes. Whoever installs it again tries it at once. The server never compiles it itself. When the server starts, the other apps run and this one is left out; after each pause it is tried again by itself. A start of the server counts anew |
| Another server version or processor type on the same folder | Uses files of its own, because the engine is part of the name |
| Several servers on one folder | An app refused here starts as soon as another server has stored its code. Each writes a complete file and renames it; the last one stays, all are valid |

The folder may take a quarter of its file system, at most 1 GiB. Files of running apps count twice, because each app keeps its nameless copy open. Room is made before a file is written: those unused for longest go first, files of running apps stay. An app that does not fit drives nothing out. Files unused for 30 days go when an app is unloaded. Several servers on one folder each count only their own copies.

## Where it does not help yet

- Only processor time and memory are held against an app. The largest app needs 12 seconds of processor time on a fast machine, the limit is 33 times that. Ten minutes on the clock are a net against a child that hangs or a machine that is too busy: the app is tried again by itself after one minute, then after two, four and eight, and from then on every ten minutes, because that is trouble of the machine and not of the app.
- Apps are prepared only for someone who wants them: the running generation or an installation. When neither wants an app any more, its preparation ends, and the child with it. An installation makes one attempt and then says that the server was too busy or had too little memory.
- When the server starts, it waits 30 seconds in all for apps without ready code. The others run by then; those that are missing show "Getting ready" to whoever opens them and are taken in as soon as they are ready. The ports of their permanent parts open then as well, within a second. Their work waits and loses no attempt. At most two apps are compiled at the same time, one on machines with fewer than four processor cores.
- Preparing never holds up the change to another generation, and neither holds up closing connections whose rights were withdrawn. An installation prepares first and then checks that nothing has changed in between.
- When another server on the same database takes a new version of an app into service, this one leaves the app out until its code is ready. It does not go on with the old version: the tables of the app already have the new form, and the rights were granted to the new version.
- When the folder cannot be used, each app is compiled twice at each start: in the child, which shows that it stays within the limits, and then in the server.

## Running it

- A server that faces the internet and one behind the VPN never share this folder. `deploy/docker-compose.enterprise.yml` gives each service a volume of its own. It is a volume and not memory: Docker mounts `tmpfs` with `noexec`, its content would be gone at every new start, and it would count against the memory limit of the service.
- After a break-in into the server, stop it, delete the folder and change the app key. A new key alone makes old files useless, deleting them removes the traces of the attacker from the folder.

On macOS nothing is stored and no child runs: apps are compiled in the server at every start. The log and the health page say so.

## What is trusted

- **The app key.** Whoever has it and can write to the folder can run code in the server. Without `APP_KEY` in the environment the key file `app.key` lies in the same `DATA_DIR`, right beside the folder: one MAC key and the code it protects in one place. Set `APP_KEY`, as `deploy/setup.sh` does, to keep them apart. Whoever can write to `DATA_DIR` and read the key can already open the two-factor and sign-in secrets of the database; the folder raises this to running code in the server.
- **The compiler.** The child limits what compiling may cost: its memory, its time, and a crash that would otherwise take the server down. It does not limit what the finished code may do. An app that takes over `acloud-compile` through a fault in it can hand back any code, and the server will sign it and run it with its own rights. Compiling inside the server has the same risk.
- **Confinement of the child.** Without Landlock in the kernel the child refuses to work and apps are compiled in the server. `ACLOUD_ALLOW_UNCONFINED=1` lets it run all the same. It then still opens no socket and no file, because its limit of open files is zero, but a child that is taken over can delete files of the server, end it, and read its memory where the system lets processes of one user do that. What older kernels lack stands under [previews](../../README.md#previews-of-pdf-and-text-files).
- **Processes of the same user.** They can reach the nameless copy through `/proc`, as they can reach the memory of the server.
- **The disk after loading.** Mapped code is read from the nameless copy when needed. Someone who writes to the raw disk below the file system is not kept out.
- **The kernel**, for nameless files, permissions and the sandbox.

`ready-apps` does not belong in a backup. `backup:create` writes tables, blobs and the key one by one and never copies `DATA_DIR`, so the folder is not in it. Whoever copies the volume by other means leaves `ready-apps` out: the server makes it anew, and after a break-in a restored folder could bring back code of the attacker with a valid MAC. Uploads, WebDAV and apps reach blobs by hash and have no way to name a path in it.
