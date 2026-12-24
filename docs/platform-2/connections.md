# How plugins connect

| Way | For | State |
| --- | --- | --- |
| Call | I need an answer now | Built |
| Event | Something happened, whoever cares may react | Built, declared and typed events in progress |
| Port | Mail, address books, chat rooms and calls, whoever provides them | Draft in `interfaces/ports` |
| Platform services | Rights, people, search, notifications, live updates, files, jobs | Built except files; see [services.md](services.md) |
| Action | Offer something to do with a thing of another app | To design |
| Slot | Show a part of one app inside a page of another | To design |
| Tool | Let an agent use the app through the one MCP gateway | To design in the SDK |

## Rules for the three open ones

**Action.** A plugin declares in code that it can do something with a kind of thing: create a work item from a mail, open a `.tex` file, send a file to a project. The other app names only the thing. The platform lists the matching actions in one menu, and the person decides by choosing. The plugin gets the reference and reads the thing with the rights of that person. Opening files of a type and entries of the New menu are actions too, not mechanisms of their own.

**Slot.** A page offers a place with the reference of what it shows. A plugin fills it with its own page part, which runs isolated under its own rights and cannot read the page around it. The administrator sees and can switch off what fills a place.

**Tool.** A function marked as a tool appears in the MCP gateway with its description and types. It has the rights of the person the agent acts for. Tools that change something say so.

Projects needs actions and tools. Slots follow after the first apps.
