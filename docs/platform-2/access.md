# Access to plugin resources

Status: shared resources, the manager guard, deny rules, lists, questions about other people, `directory` and separate budgets for calls to apps and to the platform are implemented. The list is not measured yet.

## One place for membership

Who may see or change a resource of a plugin is stored and decided by the core, never in a table of the plugin. A project, a wiki space and a calendar use the same grants. Administration, permission explorer, audit and revocation then cover every app, and a plugin cannot get it wrong on its own.

A plugin defines kinds, actions and roles in its manifest. A role is a named set of actions. The core knows no role by name.

## Shared resources

| Case | Rule |
| --- | --- |
| Kinds of resources | A resource is personal (one owner) or shared (no owner, initial grants). In a shared resource the creator is a member like any other and can be removed |
| The last manager | A change that leaves a shared resource without anyone holding `share` is refused, also when two happen at once |
| Deny rules of IAM | The same evaluation as for core resources: grants first, then rules, a deny wins. Explorer and simulator list the kinds and actions of plugins |
| What a person may access | `accessible(kind, action, page)` returns ids and actions of the caller |
| Other people | `allowed(resource, action, people)`, at most 100, and `people(resource)`, for own resources only. The caller must hold a right on the resource, or be the plugin's service identity |
| Background work | A service identity per plugin and tenant. It has no rights of a person, cannot act as one, and every call is audited as the plugin |

A rule that runs later stores who created it, and asks with `allowed` whether that person still may do it at that moment. The identity of an absent person is never stored or replayed.

## Seeing comes first

Every kind has one action that means seeing: `view`, or the one `to_see` names. Whoever may not do it holds no action on the thing at all, owner or not: `check`, lists, people, live rooms, search, notifications and sharing all answer as if there were no share. An action the kind does not declare is never held.

A notification already delivered is a message somebody has read. It stays in the list when the right is taken away later.

## Lists and questions

`accessible(kind, action, after, limit)` returns at most 1000 of the caller's resources of an own kind, ordered by id, each with the declared actions the caller may do, and the id to continue after. `allowed(kind, id, action, people)` returns those of at most 100 people who may. `people(kind, id, action, after, limit)` returns everyone who holds the action, or any action, on a resource of the app itself: the owner, the people and groups it is shared with, minus what a deny rule takes. At most 200 a page, ordered by id, each with the declared actions they may do. Someone who holds nothing on the resource gets `not-found`, the same as for an unknown one; the service identity of the plugin always gets the answer. All three decide exactly like `check`, and `allowed` answers `not-found` to a person who holds nothing as well. Unknown and disabled people are never in the answer.

## A resource nobody can manage

Deleting the last account or group that holds `share` on a shared resource leaves it without a manager. The same is true of what a deleted person owned and somebody else still has. Admin, Users lists both under "Nobody can manage this", with "Hand over", once the hourly clean-up has seen them. It shows the app, the day the thing was made and with whom it is shared; the id only if it is a number, because an app may put a title into it. Only what the list shows can be handed over, and a shared thing whose managers a rule keeps from sharing; an API client uses `PUT /admin/iam/plugin-resources/{number}/manager`. The new manager gets every declared action of the kind, the administrator cannot name themself or a group they are in, and the change is audited. A resource that still has a manager, also a disabled one, is refused. A resource with one owner goes to a person, not to a group.

The same list shows what an app left to administrators: the app, the name and size the app gave, the kind and the day, the 50 oldest of an app and the number of the rest. Nobody sees what is inside. "Hand over" gives it to an active person, "Delete" (`DELETE /admin/iam/plugin-resources/{number}`) asks first. Both are decisions, and the app carries them out: until it has answered, the row says "Being handed over" or "Being deleted" and offers only "Take back" (`DELETE /admin/iam/plugin-resources/{number}/decision`). Taking back is refused while the app is answering, after it has answered, and once the new owner has shared the thing or given it away. Once the app has been told, the row adds that the app may already have carried it out: taking back then ends the decision, but does not bring back what the app has deleted. A decision about an app that was removed is refused. After a day without an answer, or while the app is off, the row says so. An agent can do none of this.

## When a person is gone for good

`person.removed` arrives after the last day of grace, or when an administrator erases the account. While it answers this event, and only then, an app may use `farewells` for the things of that person:

- `given-to` says what the administrator chose: a person, a team folder or nobody.
- `things` lists what they owned, and what was registered as shared and nobody else manages, with whom it is shared. A thing that belongs to somebody else is never listed, also when the person could share it.
- `hand-over` names a new owner or manager: the chosen person, or somebody who already holds `share` on the thing.
- `unregister` lets a thing go that nobody else has, with its shares and every search entry that names it, also one that names something else that is still there: the app writes that entry again.

- `leave` keeps a thing that nobody else has for administrators, with a plain name and a size. The search entries that name it go. The clean-up never touches it. Administrators have at most 1,000 things of one app to decide about, then `leave` and `leave-later` answer `limit`. Once `leave` was refused for that reason, nothing of that person in this app is cleared: all of it stays, also what the app did not come to, and the hourly clean-up tells the app of that person again once there is room, at most once a day. An app that then ends `person.removed` without another `limit` has answered: what it passed over is treated like the things of anybody else. If it has not answered after 7 days, because it fails, is off or may no longer hear the event, the things appear for administrators in the same list with "The app has not answered yet", and they hand them over or delete them there. Time alone never deletes anything.

A thing somebody else still manages, or one to let go or to leave that others still have, is a `conflict`. Everything else, also a later or repeated call after the event, is `denied`.

When every app has answered, the hourly clean-up settles the rest. What nobody else has is removed with its shares and search entries, also what earlier deletions left behind. What others still have goes to the chosen person; without one it waits in the list for administrators and is never deleted. Things that were registered as shared from the start and never belonged to one person are cleared only if the person who left was the only one who had them. What belongs to an app that was removed with its data kept, or to a kind an update dropped, waits until the app or the kind is back, and no list shows it.

`leave-later` leaves something outside of that event: a thing without a registration, or one whose owner is gone. It is for the app itself in its jobs and events, never for a person, a page or a guest of the app, only for what nobody has and nobody was chosen to get, and only if the app may hear `person.removed`. Called again it corrects the name and the size. The name of a thing is text of the app: hidden and direction signs go, it becomes one line of at most 120 characters, and it is always shown with the name of the app.

What an administrator decided reaches only the app that left the thing, as `thing.handed-over` or `thing.deleted` of `platform`, with the kind and id as its subject. Whoever may hear `person.removed` hears both, there is no second question. While it answers, `new-owner` says who has the thing now, nobody if that person is gone as well, and `settled` confirms. For a deleted thing that removes the registration, for a handed over one it ends the row and tells the new owner. If the new owner is gone for good before that, `things` lists the thing in the `person.removed` of that person. What the app does not settle there goes to whom their things went, and the app hears `thing.handed-over` again, or it waits for administrators again; its registration is never cleared. Without `settled` the event comes again with the hourly clean-up, so a handler has to cope with a repeat.

`identity.standing-of` tells a job or an event whether ids belong to people who are `active`, `away` (disabled or in the time of grace), `gone` for good, or `unknown`. `active` and `away` are said only of people who own something in the app, or whom a share or a file was given to there, themselves or through a group; what is open to everyone does not count; everybody else is `unknown`. `gone` is said of everybody who is gone, because an app has to clear up after people whose shares went with them.

## Using a list

A list joins thousands of rows with the caller's rights. The app passes the ids from `accessible` as one JSON parameter. They are valid for one request and are never kept longer.

The list is not measured yet. A read-only view of the caller's rights inside the schema of the app would be a new trust boundary and needs its own review.

## People

`directory` finds and names people and groups. It is a separate capability with its own approval, because a list of all people is personal data. It returns ids and display names, and with `positions` the job title and department of a person, though not to a guest. It can also look a person up by a confirmed mail address or user name, and give the user name of an account.

## Budgets

Calls to the platform and calls to other plugins are counted separately. Many rows go through one batch statement. Long work such as an import is a job.

## Passing on rights held through a group

Whoever may share can pass on an action they hold through a group, also to themselves. That share is direct and stays when they leave the group. This is accepted: a share is a deliberate act, it is audited, names its creator and is visible to every manager of the resource. A deny rule wins over it. To end somebody's access, remove their shares or deny it, leaving the group is not enough. The sharing dialog therefore shows direct shares and group shares separately.
