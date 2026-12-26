# Ready-made apps

An app arrives as WebAssembly and is compiled to machine code before it runs. The server does this once per app, stores the result and maps the file at the next start. This saves the time and the memory of compiling.

Loading compiled code needs the only `unsafe` call of the workspace, `Component::deserialize_file` in `crates/runtime/src/ready/map.rs`. wasmtime does not examine such a file: whoever decides its content runs code with the rights of the server. `cargo xtask verify` (`unsafe-code`) fails on any other place.

## How a file is made and used

1. `acloud-compile` compiles the app in a child process: confined like the renderer and the extractor, with 4 GiB of address space, 280 seconds of CPU time, no files and no network. The app comes in through its input, the code goes out through its output. The memory of compiling ends with the child.
2. The server writes the code to `DATA_DIR/ready-apps`, under a temporary name first and then renamed. The folder has mode 0700, the files 0600.
3. In front of the code stands a MAC: BLAKE3 with a key derived from the app key for this purpose alone, over a format mark, the engine, the hash of the package, the length and the code. The engine value covers the wasmtime version, the target, the processor features and all settings that change the code.
4. To load an app the server copies the file into a nameless file and computes the MAC of the bytes it copies. Only when the MAC is right, compared in constant time, is that copy mapped. Changing or swapping the stored file afterwards has no effect.

| Case | What happens |
| --- | --- |
| File missing | Compiled and stored |
| File changed, cut off, made for another app or engine under this name, made with another app key | Deleted, compiled anew, a warning in the log |
| Folder not writable or a link, disk full, code cannot be mapped | Apps are compiled in the server until the next start, one warning in the log, "Attention" on the health page |
| The child is missing or fails | This app is compiled in the server; the first time a warning in the log, "Attention" on the health page |
| Another server version or processor type on the same folder | Uses files of its own, because the engine is part of the name |
| Several servers on one folder | Each writes a complete file and renames it; the last one stays, all are valid |

Files unused for 30 days go, and beyond 1 GiB those unused for longest go first. Files of running apps stay, even beyond the limit. While an app runs, its nameless copy takes the same space once more. Tidying happens when a new file is written.

On macOS nothing is stored and no child runs: apps are compiled in the server at every start. The log and the health page say so.

## What is trusted

- **The app key.** Whoever has it and can write to the folder can run code in the server. The key file `app.key` lies in the same `DATA_DIR`; with `APP_KEY` in the environment it does not. Whoever can write to `DATA_DIR` and read the key can already open the two-factor and sign-in secrets of the database; the folder raises this to running code in the server.
- **The compiler.** An app that takes over `acloud-compile` through a fault in it can hand back any code, and the server will sign and run it. The sandbox does not protect against this. Compiling inside the server, as before, had the same risk.
- **Processes of the same user.** They can reach the nameless copy through `/proc`, as they can reach the memory of the server.
- **The disk after loading.** Mapped code is read from the nameless copy when needed. Someone who writes to the raw disk below the file system is not kept out.
- **The kernel**, for nameless files, permissions and the sandbox.

Backups hold tables, blobs and the app key, never this folder. Uploads, WebDAV and apps reach blobs by hash and have no way to name a path in it.
