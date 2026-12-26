# The web part: hooks, architecture and the 30 % question

**30 % is not there. Honest is about 12 % (roughly 6,400 of 53,988 lines), range 9–14 %, including the 2,370 already named.** The three written-out places show why. The using file shrinks by about 40 %, but the shared part costs almost as much, so it only pays from the third or fourth user on. The bigger gain is about 130 fewer files, and one way per job instead of three to five.

Marks: **C** counted, **R** read, **S** supposed. Nothing was run or type-checked, including the new code below. Paths are relative to `/Users/henryschwerdtner/dev/a.cloud/.claude/worktrees/p2-no-chat/server/resources/js`.

## 1. Why it came to this

The rules in `server/eslint.config.js` and `server/eslint/acloud-plugin.js` produce it. Nobody chose it.

| Rule today (R) | What people do | Change |
|---|---|---|
| Effects only in `ui/hooks`, "in small named hooks" | A file per effect: all 152 effect calls sit in 65 files there (C), and "run on change" exists under about 14 names | Allow effects beside their component in `ui/` and `remote/host/`. Keep the ban in `features`, `pages`, `layouts`, `apps` |
| `document`, `window`, `querySelector` only in hooks: "wrap it in a hook" | Plain functions become "hooks" (`focusCell`, `openTab`, `leave`) | Same areas as above. Plain functions go to `ui/dom/` |
| A third `useState` is an error | `useReducer(merge, …)`, about 20 of 33 reducers | Drop the count, keep "no state copied from props" |
| `ui/` may not import `@/i18n` | `texts={{…}}` blocks, five text contexts, a 171-line key list in `RichText/labels.ts` | Allow `ui/` → `i18n`. Keep `ui/` → `features`, `http` banned |
| 300 lines per file, no lower bound | Splitting is rewarded, joining never | Keep 300, add the checks below |

New checks for `xtask`:
- An exported hook in `ui/hooks` needs two using files.
- No two exported hooks share a name.
- `new Set<() => void>()` only in `ui/store.ts`.
- Exceptions go in the allowlist with a reason.

`CLAUDE.md` still demands Material UI, while `docs/ui.md` and ESLint forbid it. The owner should correct that line.

## 2. The architecture that shall be

```
js/
  pages/       route = page: props in, title, view. Layout is set once in app.tsx
  features/X/  one folder per area, one entrance (light.ts only for lazy loading)
  remote/host/ part.ts (one shape, sends, useMoved) + one file per element
  remote/realm unchanged
  ui/
    index.ts   entrance 1: buttons, fields, dialogs, menus, tables, lists
    RichText/ schedule/ timeline/ graph/ ribbon/   one entrance each, lazy
    drag.ts  keys.ts  focus.ts  store.ts           shared base, inside ui only
    hooks/     only hooks with two or more users (about 45 files)
    dom/       plain browser functions
    shadcn/    imported by ui only
  http/  i18n/
```

**Imports:** `pages → features → ui → i18n`; `remote/host → ui, http, i18n`; `features → http`. Features do not import each other except through their entrance. `ui` knows neither `http` nor `features`.

**Where state lives**

| State | Place |
|---|---|
| Filter, sorting, open panel | Address |
| Server data | Inertia props |
| Input until saved | Inertia `useForm` / `<Form>` |
| Open, hovered, dragged | `useState` in the component |
| Shared by distant parts (bar, uploads, overlay, theme) | `createStore` |
| Plugin tree | `session` |

**An own hook is allowed** when it has two users, or when it holds a state machine worth its own test. It is not allowed as a new name for `useEffect`.

**One set for core and plugins:** `ui/DataTable` is used only by `remote/host/tables.tsx`, while eight core files build tables by hand (C). ~~Users, rules, invitations and audit should move to `DataTable`.~~ Struck on 2026-12-25: it draws one-line rows of 36 px in its own scroll area without row keys, while these tables have two-line rows, confirm in place and open by click and j/k/Enter.

## 3. Large parts: the same thing done in several ways (R)

| Matter | Today | Shall be |
|---|---|---|
| Pointer drag | Written separately in `timeline/useGestures`, `timeline/useRowDrag`, `graph/useGraphGestures`, `schedule/gridInteraction`, `useTouchCarry`. Slack is 3, 4, 4 and 8 px where I read it, holding is 420 or 400 ms | `ui/drag.ts` |
| Browser drag | `Board`, `DragList`, `SortableTree`, files. Board and list have no finger drag | Native only for files; the rest on `drag.ts`, which adds finger drag |
| Scrolling at the edge | Three versions; two scroll only while the pointer moves | One, per frame |
| Arrow keys | `useGridKeys`, `useTabKeys`, `useRovingItems`, `moveAmongButtons`, `gridNav`, tree, board, timeline, graph | One `step(key, index, count, columns)`; what a key means stays in the part |
| Suggestion menus | `field/Suggestions` and `editor/TriggerMenus` with `plugins/trigger`: two ways to find the trigger, two key handlers, two slash lists | `TriggerStore` for both |
| Focus after redraw | `useFocusRegistry`, `useFocusRequest`, `useBoardFocus` | The registry |
| Preview of a drag | `previewOf` in `machine.ts` and `intervalOf` in `gridInteraction.ts` have the same body | One |

Undo stays as it is: ProseMirror or yjs history in text, undo toasts in files. Those are two different things. The graph's pinch and the schedule's state machine also stay; they are good parts.

## 4. Three places written out

### A. `features/admin/UserDialogs.tsx`: 139 → 93 lines

Shared, new: `ui/FormDialog.tsx`, 42 lines.

```tsx
import { Form } from '@inertiajs/react'
import type { ComponentProps, ReactNode } from 'react'
import { useT } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { Button } from './Button'
import { Dialog, DialogActions } from './Dialog'
import { notify } from './hooks/snackbar'

type Props = Pick<ComponentProps<typeof Form>, 'action' | 'method' | 'transform'> & {
  title: string
  description?: string
  submit: string
  done: string
  width?: number
  onClose: () => void
  children: (error: (field: string) => string | undefined) => ReactNode
}

export function FormDialog({ title, description, submit, done, width, onClose, children, ...form }: Props) {
  const t = useT()
  const finish = () => {
    onClose()
    notify(done)
  }
  return (
    <Dialog open onOpenChange={(open) => (open ? undefined : onClose())} title={title} description={description} width={width}>
      <Form {...form} className="grid gap-3" options={{ preserveScroll: true, preserveState: true }} onSuccess={finish}>
        {({ errors, processing }) => (
          <>
            {children((field) => serverError(t, errors[field]))}
            <DialogActions>
              <Button onClick={onClose}>{t('common.cancel')}</Button>
              <Button type="submit" variant="filled" disabled={processing}>
                {submit}
              </Button>
            </DialogActions>
          </>
        )}
      </Form>
    </Dialog>
  )
}
```

New `UserDialogs.tsx`, with the same fields in the same order:

```tsx
import type { AdminUser, TeamFolderView } from '@/types/api'
import { useT } from '@/i18n'
import { MIN_PASSWORD_LENGTH } from '@/limits'
import { Checkbox, TextField } from '@/ui/Fields'
import { FormDialog } from '@/ui/FormDialog'
import { quotaToBytes, quotaToGb, type UserDialog } from './adminDialogState'
import { DeleteUserDialog } from './DeleteUserDialog'

type Errors = (field: string) => string | undefined
type Props = { dialog: UserDialog; users: AdminUser[]; teams: TeamFolderView[]; onClose: () => void }

const textOf = (value: unknown) => String(value ?? '').trim()

const detailsOf = (data: Record<string, FormDataEntryValue | undefined>) => ({
  displayName: textOf(data.displayName),
  email: textOf(data.email) || null,
  isAdmin: data.isAdmin !== undefined,
  quotaBytes: quotaToBytes(data.quota),
})

function Password({ label, error, autoFocus }: { label: string; error: Errors; autoFocus?: boolean }) {
  const t = useT()
  return <TextField name="password" type="password" label={label} helper={t('auth.setup.passwordHint', { n: MIN_PASSWORD_LENGTH })} error={error('password')} autoComplete="new-password" minLength={MIN_PASSWORD_LENGTH} autoFocus={autoFocus} required />
}

function Details({ user, error }: { user?: AdminUser; error: Errors }) {
  const t = useT()
  return (
    <>
      <TextField name="displayName" label={t('auth.setup.displayName')} defaultValue={user?.displayName} error={error('displayName')} autoFocus required />
      {user ? null : <TextField name="username" label={t('auth.setup.username')} error={error('username')} autoComplete="off" required />}
      <TextField name="email" type="email" label={t('admin.users.email')} defaultValue={user?.email ?? ''} error={error('email')} autoComplete={user ? undefined : 'off'} />
      {user ? null : <Password label={t('auth.password')} error={error} />}
      <TextField name="quota" label={t('admin.users.quota')} helper={t('admin.users.quotaHint')} inputMode="decimal" defaultValue={user ? quotaToGb(user.usage.quota) : undefined} error={error('quotaBytes')} />
      <Checkbox name="isAdmin" label={t('admin.users.makeAdmin')} defaultChecked={user?.isAdmin} />
      {user ? <Checkbox name="isDisabled" label={t('admin.users.suspendAccount')} defaultChecked={user.isDisabled} /> : null}
    </>
  )
}

export function UserDialogs({ dialog, users, teams, onClose }: Props) {
  const t = useT()
  switch (dialog.kind) {
    case 'none':
      return null
    case 'create':
      return (
        <FormDialog
          title={t('admin.users.add')}
          submit={t('admin.users.create')}
          done={t('admin.users.created')}
          action="/admin/users"
          method="post"
          width={520}
          transform={(data) => ({ ...detailsOf(data), username: textOf(data.username), password: String(data.password ?? '') })}
          onClose={onClose}
        >
          {(error) => <Details error={error} />}
        </FormDialog>
      )
    case 'edit':
      return (
        <FormDialog
          title={t('admin.users.editTitle', { name: dialog.user.displayName })}
          submit={t('common.save')}
          done={t('admin.users.saved')}
          action={`/admin/users/${dialog.user.id}`}
          method="put"
          width={520}
          transform={(data) => ({ ...detailsOf(data), isDisabled: data.isDisabled !== undefined })}
          onClose={onClose}
        >
          {(error) => <Details user={dialog.user} error={error} />}
        </FormDialog>
      )
    case 'reset':
      return (
        <FormDialog
          title={t('admin.users.resetTitle', { name: dialog.user.displayName })}
          description={t('admin.users.resetBody')}
          submit={t('admin.users.resetPassword')}
          done={t('admin.users.passwordReset')}
          action={`/admin/users/${dialog.user.id}/password`}
          method="put"
          onClose={onClose}
        >
          {(error) => <Password label={t('account.security.new')} error={error} autoFocus />}
        </FormDialog>
      )
    case 'delete':
      return <DeleteUserDialog user={dialog.user} users={users} teams={teams} onClose={onClose} />
  }
}
```

### B. `remote/host/graph.tsx`: 45 → 27 lines

Shared, new: `remote/host/part.ts`, 25 lines.

```ts
import type { ReactNode } from 'react'
import type { TreeNode } from '@a-cloud/ui/check'
import type { Json } from '@a-cloud/ui/protocol'
import type { Session } from './session.ts'
import { useMoves } from './useMoves.ts'

export type NodeOf<K extends TreeNode['type']> = Extract<TreeNode, { type: K }>
export type PartProps<K extends TreeNode['type']> = { session: Session; node: NodeOf<K>; children?: ReactNode }

export const sends =
  (session: Session, node: TreeNode) =>
  <A extends unknown[]>(name: string, detail: (...args: A) => Json) =>
    node.events.includes(name) ? (...args: A) => void session.emit(node.id, name, detail(...args)) : undefined

type Moved<N, T> = { items: (node: N) => readonly T[]; order: (item: T) => unknown; apply: (held: readonly T[], detail: Json) => readonly T[] }

export function useMoved<N extends TreeNode, T>(session: Session, node: N, { items, order, apply }: Moved<N, T>) {
  const isSame = (held: TreeNode | undefined): held is N => held?.type === node.type
  const now = () => {
    const held = session.node(node.id)
    return JSON.stringify(isSame(held) ? items(held).map((item) => order(item)) : [])
  }
  const [sent, move] = useMoves(session, node.id, `${node.type}:${node.id}`, now)
  return [sent.reduce((held, detail) => apply(held, detail), items(node)), move] as const
}
```

New `graph.tsx`; its ten texts move into `Graph`, which then calls `t` itself:

```tsx
import * as v from 'valibot'
import { contract } from '@a-cloud/ui/contract'
import { Graph } from '@/ui/graph/Graph'
import { sends, useMoved, type PartProps } from './part.ts'

export default function RemoteGraph({ session, node }: PartProps<'Graph'>) {
  const { label, edges, empty } = node.props
  const on = sends(session, node)
  const [nodes, move] = useMoved(session, node, {
    items: (held) => held.props.nodes,
    order: ({ id, x, y }) => [id, x, y],
    apply: (held, detail) => (v.is(contract.Graph.events.move, detail) ? held.map((one) => (one.id === detail.id ? { ...one, ...detail } : one)) : held),
  })
  return (
    <Graph
      label={label}
      nodes={nodes}
      edges={edges}
      empty={empty}
      onMove={node.events.includes('move') ? (id, place) => move({ id, ...place }) : undefined}
      onConnect={on('connect', (from: string, to: string) => ({ from, to }))}
      onDisconnect={on('disconnect', (from: string, to: string) => ({ from, to }))}
      onOpen={on('open', (id: string) => id)}
      onAdd={on('add', (place: { x: number; y: number }) => ({ x: place.x, y: place.y }))}
    />
  )
}
```

### C. `ui/timeline/useRowDrag.ts`: 63 → 27 lines

Shared, new: `ui/drag.ts`, 64 lines.

```ts
import { useRef, type PointerEvent } from 'react'

export type Point = { x: number; y: number }
type Press = PointerEvent<HTMLElement>
type Held<T> = { what: T; start: Point; moved: boolean; pointer: number }
type Drag<T> = {
  inside: string
  onDrag: (what: T, at: Point, start: Point, event: Press) => void
  onDrop: (what: T, at: Point, start: Point, moved: boolean) => void
  onCancel: () => void
}

const SLACK = 4
const EDGE = 48
const STEP = 18

function within(event: Press, selector: string): Point {
  const box = event.currentTarget.closest(selector)?.getBoundingClientRect()
  return { x: event.clientX - (box?.left ?? 0), y: event.clientY - (box?.top ?? 0) }
}

export function scrollAtEdge(event: Press, selector: string, axis: 'x' | 'y', inset: number): void {
  const scroller = event.currentTarget.closest(selector)
  if (!scroller) return
  const box = scroller.getBoundingClientRect()
  const [at, first, last] = axis === 'x' ? [event.clientX, box.left + inset, box.right] : [event.clientY, box.top + inset, box.bottom]
  const step = at > last - EDGE ? STEP : at > first && at < first + EDGE ? -STEP : 0
  if (axis === 'x') scroller.scrollLeft += step
  else scroller.scrollTop += step
}

export function usePointerDrag<T>({ inside, onDrag, onDrop, onCancel }: Drag<T>) {
  const held = useRef<Held<T> | null>(null)
  const own = (event: Press) => (held.current?.pointer === event.pointerId ? held.current : null)
  return {
    down: (event: Press, what: T) => {
      held.current = { what, start: within(event, inside), moved: false, pointer: event.pointerId }
    },
    move: (event: Press) => {
      const now = own(event)
      if (!now) return
      if (event.buttons === 0) {
        held.current = null
        return
      }
      const at = within(event, inside)
      if (!now.moved) {
        if (Math.abs(at.x - now.start.x) <= SLACK && Math.abs(at.y - now.start.y) <= SLACK) return
        now.moved = true
        event.currentTarget.setPointerCapture(event.pointerId)
      }
      onDrag(now.what, at, now.start, event)
    },
    up: (event: Press) => {
      const now = own(event)
      held.current = null
      if (now) onDrop(now.what, within(event, inside), now.start, now.moved)
    },
    cancel: () => {
      held.current = null
      onCancel()
    },
  }
}
```

New `useRowDrag.ts`:

```ts
import type { PointerEvent } from 'react'
import { scrollAtEdge, usePointerDrag } from '../drag'
import { dropAt, type Drop, type Reorder } from './reorder'
import type { Line } from './rows'
import type { TimelineRow } from './types'

type Props = { lines: readonly Line<TimelineRow>[]; head: number; setDrop: (drop: Drop | null) => void; onReorder?: (move: Reorder) => void }

export function useRowDrag({ lines, head, setDrop, onReorder }: Props) {
  const drag = usePointerDrag<string>({
    inside: '[data-slot="timeline-body"]',
    onDrag: (id, { y }, _start, event) => {
      scrollAtEdge(event, '[data-slot="timeline"]', 'y', head)
      setDrop(dropAt(lines, id, y))
    },
    onDrop: (id, { y }, _start, moved) => {
      const drop = moved ? dropAt(lines, id, y) : null
      setDrop(null)
      if (drop) onReorder?.(drop.move)
    },
    onCancel: () => setDrop(null),
  })
  const down = (event: PointerEvent<HTMLElement>, id: string, grip: boolean) => {
    if (onReorder && event.button === 0 && (event.pointerType !== 'touch' || grip)) drag.down(event, id)
  }
  return { ...drag, down }
}
```

### What the three show

| | Old | New | Shared |
|---|---|---|---|
| A | 139 | 93 | 42 |
| B | 45 | 27 | 25 |
| C | 63 | 27 | 64 |
| **Sum** | **247** | **147 (−40 %)** | **131** |

After these three alone the code is 31 lines longer. B pays by its second user, A probably by its third. C pays only after about three users, and holding a finger and scrolling per frame still have to go in. "Drag once" is therefore worth doing for behaviour, not for lines.

## 5. The 30 % question, block by block

These numbers come on top of the dead parts already being removed. All savings are estimates.

| Block | Lines | Leanest sensible build | Saves | Sure |
|---|---|---|---|---|
| RichText | 6,566 | One suggestion menu (110), key list gone (150), one wrapper for table and insert commands (90), one toolbar and one engine start (75, S), attributes described once for schema and check (100, S) | 550 (8 %) | Medium; about 15 of 123 files read |
| remote | 5,207 | One shape, `sends`, `useMoved`, texts in `ui`, `RemoteNode` as a map | 700 (13 %) | Good; 20 of 101 files read |
| i18n | 5,155 | `index.ts` and `feature.ts` share plural and lookup | 60 (1 %) | Good for structure; unused keys not checked |
| admin | 3,909 | `useForm` in place of five ways to save, `FormDialog` | ~~850 (22 %)~~ about 100 to 250 with step 7 as a whole | Corrected on 2026-12-25 after the first conversions |
| ui/hooks | 3,251 | Table below | 500 (15 %) | Medium; all live files read |
| files | 2,559 | One grid step, shared cells of row and tile, `DataTable` for suggestions | 200 (8 %) | Low; 8 files read |
| schedule | 1,942 | `createStore`, one preview, base drag, texts | 120 (6 %) | Low to medium |
| timeline | 1,114 | Base drag and focus, texts | 110 (10 %) | Medium |
| **Blocks** | **29,703** | | **3,090 (10 %)** | |
| pages, layouts | | Default layout; 33 pages set it by hand (C) | 350 | Medium |
| Other features | | The same form and list as admin | 600 | Low, S |
| Rest of `ui` | | Fields, selects, board, lists | 400 | Low, S |
| **New** | | | **4,440 (8 %)** | |
| Already named | | 2,370, less about 400 overlap (S) | 1,970 | |
| **Together** | **53,988** | | **about 6,400 (12 %)** | |

**Why not more:**
- About 4,600 lines are German and English texts, one key per line.
- Adapters from one description are not honest: nearly every element has its own mapping (dates, links, file addresses, icons).
- The `shadcn` wrappers I know carry the styling; I did not check all of them.
- RichText is mostly real rules: schema, tables, pasting, shared editing.

**Only with the owner's word:** writing each text key once with both languages side by side (`'x': ['Save', 'Speichern']`) would save about 2,200 more lines and reach about 16 %. Unless the build splits them again, every user then loads both languages. I would not do it.

What would reach 30 % is dropping features or moving code out. Both were excluded.

## 6. Order of steps

Each step can be joined alone.

| # | Step | Lines | Files | Guarding test |
|---|---|---|---|---|
| 1 | Change the rules, add the checks with today's cases listed | 0 | 0 | `eslint/rules.test.ts`, `escapes.test.ts` |
| 2 | "Run on change" hooks out, single-user hooks beside their user | −250 | −70 | Unit suite, both browser suites |
| 3 | `createStore` under all module stores | −120 | −3 | `hotkeys.dom`, `PageHead.dom`, `fileBar.dom` |
| 4 | `ui` may use `t`; text props and contexts out | −350 | −5 | `remote/host/*.dom`, `RichText.dom` |
| 5 | `part.ts`, then the elements in groups of ten | −500 | −5 | `moves`, `graph`, `timeline`, `calendar`, `lists` `.dom` |
| 6 | Default layout, pages joined with their views | −350 | −25 | `drive-journeys.spec.ts` |
| 7 | `FormDialog` and `useForm` in admin, then the other features; JSON answers become Inertia visits (after step 9) | ~~−1,450~~ −100 to −250 | −15 | `features/admin` tests. **First write tests for Network and AI settings; I found none** |
| 8 | One suggestion menu, RichText commands | −400 | −3 | `RichText.dom`, `pageKeys.dom`, `triggers.test`. Add one for the arrow keys in both editors |
| 9 | Focus, keys and leaving, one each | −250 | −8 | `keptFocus.dom`, `useBackCloses.dom`, `choiceFocus.dom`, `leaving.spec.ts` |
| 10 | `drag.ts`: timeline, graph, tree, then board and list, schedule last | −100 | −3 | `SortableTree.dom`, `Board.drop.dom`, `timeline.dom`, `machine.test`. **First write a finger test for board and list** |

The steps added up to about 3,800 lines when planned. Measured since: step 3 −141, step 2 −188, step 5 −25 instead of −500; step 7 is corrected above, and steps 4, 6, 8 and 10 were estimated the same way and get a new number before each begins. The remaining 650 or so are the small joinings in files, fields and RichText.

- **Step 7** needs a small server change: network, AI, permissions, sending and invitation endpoints answer JSON today and would have to answer as Inertia forms do.
- **Step 5:** check that nothing reads the old scope names (`graph:…`, `board:…`).
- **If only three steps are done:** 1, 5 and 7. They hold about half of the new savings and stop the regrowth.

## Table: all hooks, stores and contexts

"Moves" means beside its only user, or into that feature.

**Run on change, latest value**

| Hook | Does | Users | Verdict |
|---|---|---|---|
| useWhenChanged | runs when a value changes | documents, pageActions, RichText, CollabText, RichField | goes: `useEffect` |
| useLoadOnChange | loads when a key changes | 8 | goes: `useEffect`; for data `useAsyncResult` |
| useWhen, useWhenVisible, useWhileMounted, useMirror, useSurfaceLink, useInitialScroll, useBoardReveal, useFollowing, useRenewal | an effect under a name | 1–5 each | go: `useEffect` |
| useFocusWhenShown | focus the editor once shown | RichText, RichField | goes: `useEffect` |
| useAtFirstDraw, useUnasked | once, at first draw | remote shell | joined, moves |
| useCreated | create once | few | goes: `useState(create)` |
| useOpenedInPlace | notes opening in place | few | goes: effect at its user |

**Stores and the bar**

| Hook | Does | Users | Verdict |
|---|---|---|---|
| useAppPrimary, Settings, Filled, Nav, File, Passed, useStripShown | put one part in the bar | 1–2 each | joined: `useBarPart(key, value)`. It must skip empty values, or `PageHead` and `TitleField` erase each other |
| useAppPage, useAppSearch | page part, search part | 1 each | stay; both hold live functions |
| useAppBar | reads the bar | 8 | stays, on `createStore` |
| useStoredValue | value kept in the browser | FilesBrowser, recentItems, usePaneResize | stays, on `createStore` |
| theme, useResolvedTheme, usePluginTheme | theme choice, result, for frames | several | joined in one file |
| slot, newEntries, request, recentItems | small shared states | 1–3 | on `createStore`; single-user ones move |

**Measuring and time**

| Hook | Does | Users | Verdict |
|---|---|---|---|
| useElementSize | size of an element | 8 | stays |
| useMediaQuery family | screen class | many | stays; decide between 719 and 767 px |
| useFolding, useShrink | fold until it fits | BarRow; ribbon Panel | joined: `useShrinkToFit` |
| useMinuteClock, useNowSeconds | current time | 4; 3 | joined: `useNow` |
| usePassed, useSeen | element left or entered view | 2; 1 | joined |
| useEvenLeads | equal widths by script | lists, List | goes: CSS subgrid |
| useRoomBeside | room for a side pane | SidePane | goes: container query |
| useScrollReach | can it scroll further | Gallery, Tabs, TabLinks | stays, without its arrow keys |
| useTimelineView, useGraphCanvas, gridMeasure, usePaneResize, useFolded, useKeyboardOpen | view of one part | 1 each | move |

**Focus and keys**

| Hook | Does | Users | Verdict |
|---|---|---|---|
| useFocusRegistry | focus an entry by key | 8 | stays: `ui/focus.ts` |
| useFocusRequest, useBoardFocus | focus after a redraw | Graph, Timeline; Board | joined with the registry |
| useReturnFocus, returnFocus | focus back on closing | 3; Menu | joined |
| keptFocus | keeps focus across visits | app.tsx | stays |
| useReveal, useRevealBeside, useRevealEntry | scroll into view | 1 each | joined: `useReveal` |
| useHotkeys, useKeyMap, hotkeys | page-wide keys, twice | 5; 8 | joined on the registry |
| useListKeys | j, k, Enter in lists | 4 admin views | stays |
| useGridKeys, useTabKeys, useRovingItems | arrow keys | 3; 1; 1 | joined: `ui/keys.ts`; tabs by Radix |
| useKeyTips, useDockFocus, focusCell, focusNext | keys or focus of one part | 1 each | move |
| useOutsideClick, useFrameEntered | press outside, or in a frame | 3; 2 | Radix does the first; the second stays |

**Dragging**

| Hook | Does | Users | Verdict |
|---|---|---|---|
| dnd, useDropTarget | files onto folders | 6 | stays, for files only |
| usePageDrop | files dropped on the page | DropArea | moves |
| cardDrag, listDrag, useTouchCarry, useTouchLock | card, list, finger | 1 each | go: `ui/drag.ts` |
| useAutoScroll | scroll at the edge | 2 | into `ui/drag.ts` |
| useMarquee | selection box | BrowserSurface | moves |

**Writing, leaving, loading**

| Hook | Does | Users | Verdict |
|---|---|---|---|
| useDebounced, useDebouncedCallback, debounce, useToldText | wait until typing rests | 4; 2; –; 1 | one file |
| useCommitting | save on leaving a field | fields, CommitInput, TitleField | stays |
| useWritten, writing, frameWriting, useTyping | is somebody writing | 4; 1; 1; 1 | joined |
| useLeaveGuard, useUnsavedPage | ask before leaving | 1–2 each | joined |
| useBackCloses | back closes the top layer | overlays | stays |
| useAsyncResult | load by key, with cache | 13 | stays; takes over `useAsk` and `useResource` |
| useNavigating | is a visit running | Shell | moves |
| usePollWhile | repeat while true | Installations | goes: `usePoll` |
| useTelling, useFed, useFramed, useSessionGuard, useFieldCheck, arrivals | need of one part | 1–2 each | move |
| Eight dead hooks (useFeed, useNearTop, useAnswer, useInitial, useNotice, useMicLevel, usePicture, usePendingVisit) | – | 0 | already going |

**Plain functions, not hooks:** clipboard, frameReach, followLink, outside, leave, openTab, documentLanguage, csp, createPart, tickBox, plainEnter, platform, saveText, passkey, snackbar, noticeHost, pageSaid, browserNotifications, surfaceEnvironment, historySteps, ownVisits, beforeUnload go to `ui/dom/`. `beside` moves to `schedule`.

**Hooks outside the folder (about 70).** I found these by search and read only part of them.
- **Same name twice, rename or join:** useUploads (feature and ui), useLocale (`i18n/index` wraps `locale`), useLabels (RichText's goes, the calendar's moves into `ui`), useFolded (Crumbs and Ribbon), useArrivals.
- **Go:** useAsk → `useAsyncResult`; useScheduleText and ribbon text contexts → `t`; useTold and useTexts, once text props are gone (S).
- **Joined:** useMoves gets `useMoved` on top; useSession readers get one `useNode(session, id)`, since about 17 places write that subscription out (C).
- **Stay:** the rest, each beside its part.

**Stores.** These build the listener set by hand and go onto `createStore`: appBar, arrivals, hotkeys, newEntries, request, slot, theme, useStoredValue, listDrag, frameWriting, overlayState, uploads, confirmation, `i18n/index`, `schedule/machineStore`, TriggerStore, kept, words. The plugin `session`, TextEngine and the shared-editing session keep their own, because they are more than a value.

**Contexts (18)**

| Context | Verdict |
|---|---|
| LabelContext, FieldLabels, NavWords, ScheduleTextContext; the text part of RibbonContext | go with step 4 |
| WrittenHere | joined with "is somebody writing" |
| ListRowsContext, InStrip; the state part of RibbonContext | stay |
| Away, Reader, Folds, NamedByFrame, OwnHeading, Filled, InProperty, OpenedWith, PanelInPlace (remote) | stay; they say where an element stands |