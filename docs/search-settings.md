---
description: The search works from the start. Decide if it may also look for what a text means.
---
# Search

The search finds files, what is written in them, people and what the apps hold. Everybody finds only what they may open. There is nothing to set up for this.

## Search by meaning

A search for "holiday plans" can also find a note about a summer trip. This is off at first. You turn it on in **Admin** under **Search**.

- The database needs the extension pgvector, version 0.8 or later. [The database image](database-image.md) has it.
- Somebody has to work out what a text means: the [service that comes with a.cloud](../deploy/embed.md) on your own server, or another one you name. With another one, the texts leave your server, and you are asked to confirm that.

## After turning it on, or after a restore

New and changed content is taken in by itself. For what was there before, press **Index everything** once. **Index queue** shows how much is still waiting.
