# Writing a plugin

A plugin author writes ordinary functions. WebAssembly, WIT, the broker, grants, tenants, connection pools, fuel and signing do not appear in the code. The simple way is the fast and the safe way; there is no second, faster way to learn.

This page is the target the SDK is measured against. Nothing here exists yet unless the state table says so.

## What it should look like

```rust
use acloud::prelude::*;

#[derive(Table)]
struct Note { id: Id, title: String, done: bool }

#[get("/notes")]
fn list(page: Page) -> Result<Json<Vec<Note>>> {
    Note::query().order_by("title").page(page).json()
}

#[post("/notes")]
fn create(input: Json<NewNote>) -> Result<Json<Note>> {
    let note = Note::insert(input)?;
    acloud::db::save()?;
    contacts::notify(note.id, &me()?.id)?;
    Ok(Json(note))
}
```

`contacts` is another plugin. Its functions come from `acloud add contacts`, with types and completion in the editor. A call looks like a local call and returns a `Result`.

```sh
acloud new notes
acloud dev
acloud add contacts
acloud test
acloud publish
```

`acloud dev` builds, installs, grants for the local instance, migrates and reloads on save. No account, key or registry is needed to start.

## What the platform does without being asked

| Author writes | Platform adds |
| --- | --- |
| A table | Schema, tenant column, isolation, key per tenant, migration from the difference to the last version |
| A query | Prepared path, pooled connection, limits, paging |
| Several changes in one function | One transaction, rolled back on an error |
| A call to another plugin after a change | `save()` first, so nobody hears of a change that is undone later |
| A call to another plugin | Binding, check of the right to call, reuse of the instance, block copy |
| `me()` | The verified user of this call, never a parameter |
| A used capability | An entry in the manifest, so the permission request is complete and never wider than the code |
| A page | The `ui` library, theme, language and accessibility of the core |

## Fast without effort

- Loops that call one by one are found: `acloud test` fails with the line and the batch function to use.
- A query without a usable index is reported in development, with the index to add.
- Every plugin gets a budget for time and calls per request. `acloud test` prints both and compares them with the last version.
- The template has no slow variant to outgrow: the first version of a plugin uses the same path as the largest.

## Errors

An error names the line of the author, what is missing and the command that fixes it. Terms of the platform's inside, such as store, linker or component, do not appear. Example: `notes may not read contacts yet. Run: acloud add contacts`.

## Limits stay visible

Hiding the platform does not hide consequences. A call to another plugin can fail, be denied or take time, so it returns a `Result` and is marked in the editor. What an administrator has to approve is shown before publishing.

## Languages

Rust first. The interfaces are WIT, so other languages can follow with the same names and rules. Raw WIT stays open for those who want it, with the same checks.

## Proof

- Someone who does not know the platform gets from `acloud new` to a working plugin with a table, a page and a call to another plugin in 15 minutes, with the guide only.
- Projects is written with this SDK and no private access. Whatever is awkward there is fixed in the SDK, not worked around in Projects.
- The same operation written with the SDK and by hand against WIT differs by less than 5 % in time.
- An `xtask` check refuses platform terms in SDK error texts and in the template.

## State

| Part | State |
| --- | --- |
| SDK crate, macros, `acloud` command | Not implemented in this form; `acloud-plugin` exists for the old host |
| Manifest from used capabilities | Not implemented |
| Reports for loops and indexes | Not implemented |
