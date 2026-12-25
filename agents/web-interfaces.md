# Web part: where the lines go, requests, and uniform interfaces

I only read: nothing was run, built or measured. **C** = counted, **R** = read in code, **S** = supposed or estimated.

**Short answer**
- **Lines:** without losing a feature, about 2,400 of 53,988 can go (4–5 %). 30 % is reachable only if the owner moves the large app-only parts out of the core.
- **Requests:** halving them on normal navigation looks realistic. Nearly every page visit causes a second request, and that request runs the whole page handler again.

**Conflict to settle first.** CLAUDE.md and your brief say Material UI. `package.json` has none, and `docs/ui.md` says it is gone and that ESLint rejects it. The code uses Radix, Tailwind and shadcn. I designed for the code as it is.

## 1. Where the lines go

All **C**: non-blank lines, without `*.test`/`*.spec` files.

| `server/resources/js` | Lines |
|---|---|
| `ui/RichText` | 6,566 |
| `ui/hooks` | 3,251 |
| `ui/schedule` | 1,942 |
| `ui/timeline` | 1,114 |
| `ui/ribbon` | 806 |
| `ui/chart` / `ui/graph` | 652 / 631 |
| `ui`, rest | 8,972 |
| **`ui` total** | **23,934** |
| `features/admin` | 3,909 |
| `features/files` | 2,559 |
| `features`, rest | 7,835 |
| `remote` (draws plugin pages) | 5,207 |
| `i18n` | 5,155 |
| `pages` | 926 |
| `http` | 852 |
| `apps`, `layouts`, `types`, rest | 722 |
| **`js` total** | **51,099** |

- Beside `js`, `dev`, `mock`, `css`, `views` and `listings` hold 2,133 lines (**C**). I could not place the remaining 756.
- `dev` and `mock` (about 1,775) are test support. Calling them tests is not a saving.

### Can go now

**No production importer (1,341 lines, C).** Each was searched by import path. Tests, demo pages and entries in `docs/feature-map.toml` must go with them.

| Parts in `ui/` | Lines |
|---|---|
| `MessageInput`, `messageInput/*`, `EmojiPicker`, `FileMenuButton` (chat) | 362 |
| `Feed`, `useFeed`, `feedAnchor`, `useNearTop` (chat) | 271 |
| `ImageCropper`, `crop/*`, `usePicture`, `Slider` | 182 |
| `TextArea`, `textSelection` | 96 |
| `kit/CommandPicker`, `kit/ChoiceGroup` | 79 |
| `ZoneGate` | 76 |
| `PersonPicker` | 73 |
| `progressToast`, `payloadDrag` | 58 |
| `useAnswer`, `useNotice`, `useInitial`, `hooks/download` | 42 |
| `useMicLevel` (calls) | 38 |
| `AvatarPicker` | 36 |
| `PreviewButton`, `MediaButton` | 28 |

- Risk is low: plugins reach the core through the contract in `@a-cloud/ui`, not through these files.
- `ZoneGate` needs a look. The feature map cites its test as proof, but no page shows the card.

**Joinings (estimates, S)**

| What | Saves | Risk |
|---|---|---|
| 23 pages in `pages/account` and `pages/admin` (366 lines, **C**) differ only in names: use Inertia's `layout` option and let `Page` set the title | 250 | low |
| `AiSettingsView` (204), `NetworkView` (239), `SendingView` (132), `EmbeddingsCard` (90) and `RegistriesPanel` (98) each build their own form state: one form way | 350 | medium |
| Seven hand-built tables beside `ui/DataTable`, which only plugins use today | 150 | medium: phone layout |
| `CommitInput`, `NameField`, `TitleField`, `QuickEntry`, `kit/InlineInput`: one base for editing in place | 120 | medium: keyboard and focus |
| Unused translations, e.g. `audit.hint`, `audit.text`; needs an `xtask` check | 100 | low |
| `http/resource.ts` and `resources.ts` (79, **C**), a home-made cache with one user, `DeletionPlan`: use an optional prop | 60 | low |

Together with the dead parts: **about 2,370 lines, 4.4 %.**

**What I did not find**
- `types/api.ts` is already generated (290 lines), so there is little to gain in types.
- I found no large block of styles repeating the theme, but did not check this file by file.

### Only with the owner's word

| Decision | Lines |
|---|---|
| Parts only an app could want: RichText, schedule, timeline, ribbon, graph, board, plus their adapters in `remote/host` and `i18n/*/richtext` | 12,364 (**C**) |
| Technical engine view `features/plugins/engine` and its texts, beside the App Store | 1,007 (**C**) |
| Built-in AI panel, settings and stream, without texts | 877 (**C**) |
| Audit log: one phrase per action instead of label plus sentence | about 180 (**S**) |

- With all four the total is about 16,800 lines, **31 %**. But 12,364 of them would be **moved** to the SDK repository, not deleted.
- That move costs something: plugin pages are drawn by the core, so each app would have to bring these parts itself. Bytes per app may rise, and the shared look gets harder to keep.
- My advice: delete the 2,370, decide on engine and AI, and leave the 12,364 until after the release.

## 2. Requests and bytes

### What happens today (R)

**First load of any signed-in page**
1. The document, with all props inside.
2. Scripts, styles and one Inter font. The Files page loaded 36 files on 2026-12-16: 389 KB of JavaScript (gzip) against a target of 230 (`docs/quality-targets.toml`).
3. The language file, requested only after `app.tsx` runs. The page is not drawn before it arrives, and it holds the texts of every area, including administration.
4. A deferred request for `notifications` and `badges`.
5. The event stream `/news/stream`. Its `hello` event **loads `notifications` again**.

**Every later visit:** the page, then the deferred request again. `badges` is marked `once`, `notifications` is not.

| Way | Extra on top |
|---|---|
| Files, folder | `openers` on every visit. A folder is prefetched as soon as the pointer enters its row, without the delay Inertia's `Link` has. |
| Starred, trash | All entries, without paging |
| App page | A second event stream if the page watches data. `plugin`, `view`, `files` and `watching` are resent on every partial reload. |
| Settings | Nothing notable |
| Administration, one person | Up to 500 other people, all groups and all team folders |
| Administration, permissions | All people and all resources |
| Search palette | One request per typing pause of 180 ms, from 2 letters; older ones are cancelled |
| Notifications | A poll every 60 s besides the stream |

### Sent twice or too much
- **Page handlers run twice.** They load their data before rendering, so a request for `notifications` alone still runs them. On `/admin/users` that includes storage use for up to 100 people, on every poll. Only plugin pages skip this (`is_for_the_shell`).
- **Shared props on every visit:** `installedApps`, `instance`, `preferences`, `access`, `me`, `openers`.
- **`passwordMinLength` is sent everywhere and read nowhere.** The forms use a fixed 10 from `limits.ts`, so a stricter policy shows the wrong hint. This is a bug.
- **File actions run one by one.** Trashing 50 files is 50 visits in a row, each with a redirect and a reload of the list (about 100 requests).
- **Every change empties the prefetch cache twice** (`app.tsx`).

### What would halve it, in this order
1. **Make `notifications` `once`,** as `badges` already is. Refresh it by stream or explicit reload. Normal visits drop from two requests to one.
2. **Ignore the first `hello`; poll only while the stream is down.**
3. **Load page data in `inertia::lazy`,** as `home.rs` does, so partial reloads skip it.
4. **Make `installedApps`, `instance`, `preferences` and `openers` `once`,** reloaded after a change. Keep `access` on every visit, because the network zone can change.
5. **One route for many files,** taking a list of ids. `SelectedIds` exists as a type; the action routes do not.
6. **Move choices for dialogs to `inertia::optional`,** loaded when the dialog opens.
7. **Start the language file from the document** and split out the administration texts.
8. **Delay folder prefetch** as `Link` does, and page starred and trash.

**Risk of step 4:** `once` props survive sign-in and sign-out. Leave the key out for signed-out visitors, as `badges` does, and make sign-out a full page load.

**Do they exist?**
- **Browser, Inertia 3.12.0 (R):** `once`, deferred, prefetch with tags, polling, `optimistic`, `InfiniteScroll` and the `layout` option are all there.
- **Server, `inertia-laravel-rust` 0.1.2:** `defer`, `lazy`, `optional`, `always`, `scroll_with` and `.once()` are used in this repo. `.once()` appears only on a deferred prop; whether it works on `lazy` is **S**, because the source lies outside the worktree.

### How to measure
- Extend `e2e-plugins/measure.spec.ts`, which already records responses. For each of the seven ways, log requests, transferred bytes and handler runs, on first and second visit, plus five idle minutes.
- Use a release build with real data; the mock server does not show handler cost.
- Use `pnpm sizes` for scripts. Put the limits in `docs/quality-targets.toml` and let `xtask` fail above them.

## 3. One way for each thing

The "after" code is a proposal. `Page` with a head title, `useSettingsForm`, `FormDialog`, `pagingOf` and `useAction` do not exist yet.

**Page** (`pages/admin/Health.tsx`, 16 lines)
```tsx
// before
<><Head title={t('admin.nav.health')} /><HealthView checks={checks} /></>
Health.layout = (page) => <SuiteLayout>{page}</SuiteLayout>
// after: default layout in app.tsx, Page sets the head title
export { HealthView as default } from '@/features/admin'
```
Keep the lazy loading that `features/admin/index.ts` provides today.

**Form** (`AiSettingsView.tsx`)
```tsx
// before: own reducer, own busy flag, the server's reason is lost
try { await call('put', '/admin/ai', {...}) } catch { notifyError(t('shell.ai.failed')) }
// after: Inertia's useForm inside, errors at the field
const form = useSettingsForm('/admin/ai', settings, { saved: 'admin.ai.saved' })
<TextField label={t('admin.ai.model')} {...form.field('model')} />
```
The server then answers with a redirect or field errors, not JSON.

**List with paging** (`UsersView.tsx`, `AuditView.tsx`)
```tsx
// before: own table, two IconButtons; audit has its own "older" button
<IconButton icon={ChevronLeftIcon} disabled={offset === 0} onClick={...} />
// after
<DataTable label={t('admin.users.title')} columns={columns} rows={users} paging={pagingOf(page, go)} />
```
Filters and position live in the address, and each visit names its props in `only`, as `usersQuery.ts` already does.

**Dialog** (`TeamFolderDialog.tsx`)
```tsx
// before: FormData by hand, no field errors, no busy state
router.put(url, { name: String(data.get('name') ?? '') }, { ...keep, onSuccess: onClose })
// after: owns Form, buttons, busy state, errors, closing and the message
<FormDialog title={folder.name} action={url} method="put" saved="admin.teams.saved" onClose={onClose}>
  {(errors) => <TextField name="name" error={errors.name} />}
</FormDialog>
```

**Call with an error** (`Notifications.tsx`)
```tsx
// before: every failure reads "Something went wrong"
try { await call('post', '/notifications/read', body) } catch { notifyError(t('error.generic')) }
// after: failureText names the reason, as SendingView does
const read = useAction(() => call('post', '/notifications/read', body), { reload: ['notifications'] })
```
Rule: if it changes what the page shows, use an Inertia visit. Use `call` only when the answer itself is needed, such as a new secret, a test result or suggestions.

## Order of work
1. Delete the dead parts and fix the password hint.
2. Record today's requests, then do steps 1–4 of part 2.
3. One person builds the five shared pieces and converts one page with each.
4. Then split by folder: `admin`, `account` with `security` and `sso`, `files`, `store` with `plugins`. Each shared piece gets an `xtask` or ESLint check, so the old way cannot return.