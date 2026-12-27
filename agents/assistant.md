# Step 7: the assistant (a page to decide on, no code yet)

Read on main 06fbf7227. Lines are counted, sizes after the move are estimates.

## What is there

| Place | Lines | Does |
| --- | --- | --- |
| `server/src/ai` | 1,850 | The talk with a model, five providers, settings, three tools, what waits for a yes, saving a table as CSV |
| handlers `ai`, `admin_ai` | 326 | Input, answer, stream |
| `crates/mcp` | 1,472 | The protocol for agents outside, keys, limits, trail, ten tools, tools of apps |

- **Two tools exist twice and differ.** `search_suite`: files and people with a piece of the text for agents, every kind without it for the assistant. `find_photos`: the assistant asks the database for pictures; `mcp` takes the first 200 names that match and then looks for pictures among them, so it can miss some.
- **The assistant only reads.** Its three tools are search, photos and "draw a table or chart". The question "may I do this?" (`pending`, `confirm`) therefore only ever comes when the administrator chose "always ask".
- `mcp` reads the assistant's settings a second time, out of raw JSON.
- The assistant does not know the tools of apps. `mcp` does, through the trait `AppTools`.

## One set of tools: yes

**New package `crates/tools`**: name, description, input and doing of each built-in tool, once. `mcp` and the assistant translate only: one into the protocol, the other into the form of the provider.

```
pub struct Caller<'a> { ctx: Ctx<'a>, key: Option<&'a AgentSession>, place: (&ZoneSnapshot, &TrustContext) }
pub struct Tool { name, about, input, writes: bool }
pub struct Done { text, data, pictures: Vec<i64>, trail }

pub fn all() -> &'static [Tool]
pub async fn run(cloud: &Cloud, caller: &Caller<'_>, name: &str, input: &Map) -> Result<Done, Refused>
pub fn fenced(what: &str, text: &str) -> String
```

- **Who may reach what is decided in one place.** With a key: only its folders, as today. Without: what the person may see. `Caller` is the only way in, so a tool cannot forget it.
- **What differs stays outside:** limits for each key and its record in `mcp`; pictures as data and links for the page in the assistant.
- **The fence around foreign text is one:** the one of `mcp`, which also takes out signs nobody can see. The assistant's own goes.

**Against it:** a third package for about 500 lines. Without it, `mcp` would have to be used by the assistant, and the assistant would then depend on the protocol and its crate `rmcp` only to search files. That is worse.

## `crates/assistant`

| Public | Called by |
| --- | --- |
| `Settings`, `load`, `save`, `view`, `public_status` | handlers `ai`, `admin_ai`, `middleware/inertia` |
| `Policy::of(settings)`: agents allowed, closed apps | `mcp`, instead of reading the JSON itself |
| `test_connection` | handler `admin_ai` |
| `talk(caller, settings, request, sink)` | handlers `chat` and `chat_stream`, today two functions |
| `confirm` | handler `confirm` |
| `save_table` | handler `block_action` |

**Stays in the server** (about 250 lines): input and its checks, the stream, sealing the key of the provider (`vault` belongs to the server; the package gets the open key), who is signed in and from where, the implementation of `AppTools`.

**Depends on:** `tools` on `base`, `core`, `files`, `people`, `rights`, `search`. `assistant` on `api`, `base`, `core`, `files`, `outbound`, `rights`, `tools`. `mcp` on `assistant` (only `Policy`), `tools` and what it has, without `files` and `search`. No new crate from outside. No SQL in either: settings go through `base`.

## Order, each with its own hash

1. `crates/tools` out of `mcp`; `mcp` answers as before. Its tests (879 lines with the real client) are the guard. The photo search is mended here, red first.
2. The assistant uses `tools`; its own two go.
3. `crates/assistant`: settings and providers, then the talk.

About 2,200 lines leave the server or `mcp`, about 1,900 stand in the two packages.

## Faults seen while reading

- `find_photos` of `mcp`, as above. `search_files` too: it looks for the folders of the key only among the first 200 matches of the whole account.
- The name of the open file stands unmarked in the instructions to the model, other names from outside are marked. A weakness; mended with step 2.
- Fixed sentences to the person are German in every language ("Maximale Schrittzahl erreicht.").
- The stream does not stream the answer: it comes in one piece at the end. Only what the tools do is told on the way.
- `threadId` and `pageId` are sent and read by nobody.

## Questions, with what I do if nobody answers

1. **May the assistant write** (folder, text file, move, trash)? The tools would be there after step 2, and the question before each one exists. *I leave it reading only: it is a new feature, not a move.*
2. **Tools of apps for the assistant?** Same way as in `mcp`. *Not now.*
3. **A ready crate for the providers** instead of 592 lines of our own? None of them was looked at. It would have to send through `outbound`, or a server somebody named could be reached past the rules. *I keep our own.*
4. **English sentences for the German ones?** They are words on the screen. *I ask first: codes from the server, words in the web, German as today.*
