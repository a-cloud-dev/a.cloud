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

Deleting the last account or group that holds `share` on a shared resource leaves it without a manager. A site administrator can then name one, `PUT /admin/iam/plugin-resources/{number}/manager`. The new manager gets every declared action of the kind, the administrator cannot name themself or a group they are in, and the change is audited. A resource that still has a manager, also a disabled one, is refused.

## Using a list

A list joins thousands of rows with the caller's rights. The app passes the ids from `accessible` as one JSON parameter. They are valid for one request and are never kept longer.

The list is not measured yet. A read-only view of the caller's rights inside the schema of the app would be a new trust boundary and needs its own review.

## People

`directory` finds and names people and groups. It is a separate capability with its own approval, because a list of all people is personal data. It returns ids and display names. It can also look a person up by a confirmed mail address or user name, and give the user name of an account.

## Budgets

Calls to the platform and calls to other plugins are counted separately. Many rows go through one batch statement. Long work such as an import is a job.

## Passing on rights held through a group

Whoever may share can pass on an action they hold through a group, also to themselves. That share is direct and stays when they leave the group. This is accepted: a share is a deliberate act, it is audited, names its creator and is visible to every manager of the resource. A deny rule wins over it. To end somebody's access, remove their shares or deny it, leaving the group is not enough. The sharing dialog therefore shows direct shares and group shares separately.
