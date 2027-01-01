# Your own app registry

A registry is a folder of signed files that any static web server can serve. An administrator adds its address and its public key. Then its apps appear in the App Store of that server.

The official catalog is [a-cloud-dev/registry](https://github.com/a-cloud-dev/registry). How to write an app is in the guide of the SDK, [a-cloud-dev/sdk](https://github.com/a-cloud-dev/sdk).

## Publish

The tool is `acloud-plugin` of the SDK.

```sh
acloud-plugin keys
acloud-plugin publish --to ../registry --url https://plugins.example.com/
```

- `keys` creates your key pair once and prints the public key. The private key stays in your settings folder. Keep it out of every repository.
- Run `publish` in the folder of the app, or name it with `--dir`. It checks and builds the app, signs it and writes `index.json`, `index.json.sig` and the files of the version into the folder. `--url` is needed the first time.
- Serve the folder as it is at that address.
- Every further `publish` adds a version. A published version never changes. A folder signed with another key is refused.
- The index says for every app which a.cloud it needs (`minAcloud`). An older a.cloud names that version in the App Store instead of offering the app or its update. The number an a.cloud offers is `OFFERS` in `crates/plugins/src/offers.rs`; it goes up when apps get a new function or a new part of the kit.

To sign on another machine, build one file with `acloud-plugin package` and sign it with `acloud-plugin sign <file>.acpkg`.

To try a registry on your own machine:

```sh
acloud-plugin publish --to ../published --url http://127.0.0.1:8099/
python3 -m http.server --bind 127.0.0.1 --directory ../published 8099
```

## Trust it on a server

An administrator, under **Administration**, **App sources** (named so since a.cloud 0.8.5; before, it is **Plugin store** under **Advanced**, and the tabs are called **Registries** and **Plugin engine**):

1. Tab **Sources**, **Add source**: a name, the address of `index.json` and the public key. Compare the key with the one the publisher gave you over another way.
2. **Check now** reads the list.
3. Tab **Trust and permissions**, **Trusted sources**: turn on **Trust apps from** this registry. Until then nothing from it can be installed.
4. Install its apps in the **App Store**.

Turning the trust off stops the apps from this registry at once.

The server remembers (since a.cloud 0.8.5) from which source an app was installed, and only that source can update or withdraw it. An app without a recorded source, installed before servers kept it, cannot be withdrawn until its first update.

When a registry moves (possible since a.cloud 0.8.5), add it again with the same name, the new address and the same key. Trust stays, and so does the read token when the new address is on the same host; on another host it is deleted. The same name with another key is refused.

The server checks the signature of the index, and the digest and signature of every package. An address that an administrator enters may be in a private network and may use plain HTTP. Files that the index points to on another host must be public.

## The index

*Available since a.cloud 0.8.5.*

`acloud-plugin` writes `index.json`. This is what a server reads about authors and withdrawn versions. Names are written like `downloadUrl`; only `generated_at` and `public_key_ed25519` are older and keep their form.

| Field | Meaning |
| --- | --- |
| `packages[].authorSignature` | `{ "key", "signature" }`: the public key of the author and the signature over the package, both Ed25519 in small hex letters. May be left out. |
| `withdrawn[]` | `{ "id", "versions", "action", "reason" }`: `versions` is a list or `"all"`, `action` is `"warn"` or `"stop"`, `reason` has a text for `en` and `de`. |
| `keyChanges[]` | `{ "id", "from", "to" }` and either `signature` or `replacedByStore: true`. |
| `generated_at` | When the index was written, in seconds since 1970. A server refuses an index that is older than the one it has. |

The author of an app is remembered with its first version that names one. Later versions must come from the same key.

- **A new key.** The old key signs the text `acloud-key-v1`, the id, the old and the new key, each on its own line. Servers take the new key over and tell their administrators. All versions that stay listed have to be signed with the new key.
- **A lost key.** The registry writes `replacedByStore: true`. Each administrator is then asked on the page of the app. Under **Details** the page shows the first 16 characters of both keys in groups of four, and the author can read out the same ones from `acloud-plugin keys`.

An entry of `keyChanges` that cannot be read or is not validly signed is left out and named in the state of the source. A withdrawal that cannot be read is never left out: the server then refuses the whole index, keeps the one it has and shows the fault at the source.
