import { Suspense, lazy, useReducer, useRef, useState } from 'react'
import { flushSync } from 'react-dom'
import { Head, router, usePage } from '@inertiajs/react'
import type { Crumb, FileEntry } from '@/types/api'
import { urls } from '@/http/url'
import { loadTexts, useT } from '@/i18n'
import { useStoredLocale } from '@/i18n/locale'
import { PageTitle } from '@/ui/PageHead'
import { Button, IconButton } from '@/ui/Button'
import { Empty } from '@/ui/Empty'
import { readyView } from '@/ui/readyView'
import { whenIdle } from '@/ui/timers'
import { useNow } from '@/ui/hooks/useNow'
import { matches, useHotkeys } from '@/ui/hotkeys'
import { useWhileMounted } from '@/ui/hooks/useWhileMounted'
import { useStoredValue, writeStored } from '@/ui/hooks/useStoredValue'
import { collectDropped, upload } from '@/features/upload/light'
import { Viewer } from '@/features/viewer'
import { BulkShareDialog, ShareDialog } from '@/features/share'
import { appsFor } from '@/features/opening/light'
import { begins } from '@/features/beginning/light'
import { useStore } from '@/store'
import { beginEntries } from './beginEntries'
import { BrowserSurface } from './BrowserSurface'
import { Breadcrumbs } from './Breadcrumbs'
import { FilesEmpty } from './EmptyViews'
import { newFolder } from './newFolder'
import { FilterChips } from './FilterChips'
import { Toolbar } from './Toolbar'
import { perform, shortcut, type CommandContext } from './browserCommands'
import { noDialog, reduceDialog } from './dialogState'
import { availableActions } from './entryActions'
import { applyFilters, isFiltering, noFilters, type Filters } from './filters'
import { actionIcon, actionLabel, barActions, buildMenu } from './entryMenu'
import type { MoveTarget } from './fileVisits'
import { moveEntries } from './lateVisits'
import { emptySelection, prune, reduceSelection, selectOnly } from './selection'
import { sortEntries } from './sorting'
import { selectParam } from './selectParam'
import { nextCursor } from './nextCursor'
import { filterParams, filtersFrom, nextSorting, parseParams, sortingFrom, withParams, type SortKey, type ViewKind, type ViewParams } from './viewState'
import { SearchIcon } from 'lucide-react'

type BrowserSource = {
  view: ViewKind
  entries: readonly FileEntry[]
  total?: number
  folder: FileEntry | null
  crumbs: readonly Crumb[]
  query: string
}

const isFindKey = (event: KeyboardEvent) => matches('mod+f', event) && !event.shiftKey
const isInDialog = (target: EventTarget | null) => target instanceof Element && target.closest('[role="dialog"]') !== null

const LAYOUT_KEY = 'acloud.layout'
const READY_MS = 1000
const selectionBarView = readyView(() => import('@/ui/SelectionBar').then((module) => module.SelectionBar))
const SelectionBar = selectionBarView.View
const InlineTasks = lazy(() => import('./InlineTasks').then((module) => ({ default: module.InlineTasks })))
const RenameField = lazy(() => import('./InlineTasks').then((module) => ({ default: module.RenameField })))
const FileDialogs = lazy(() => import('./FileDialogs'))
const DetailsPanel = lazy(() => Promise.all([import('./DetailsPanel'), loadTexts(['details'])]).then(([module]) => ({ default: module.DetailsPanel })))

export function FilesBrowser({ source }: { source: BrowserSource }) {
  const t = useT()
  const locale = useStoredLocale()
  const page = usePage()
  useStore(begins)
  useWhileMounted(() => whenIdle(() => void selectionBarView.prepare().catch(() => undefined), READY_MS))
  const { view, folder, crumbs } = source
  const parentId = folder?.id ?? null
  const params = parseParams(page.url)
  const sorting = sortingFrom(view, params)
  const layout = useStoredValue(LAYOUT_KEY, 'list') === 'grid' ? 'grid' : 'list'
  const now = useNow() / 1000
  const cursor = nextCursor(page.scrollProps)
  const [rawFilters, setRawFilters] = useState(noFilters)
  const filters = parentId === null ? rawFilters : filtersFrom(params)
  const entries = parentId === null ? sortEntries(applyFilters(source.entries, filters, now), sorting, locale) : source.entries
  const allEntries = source.entries
  const ordered = entries.map((entry) => entry.id)
  const [rawSelection, dispatchSelection] = useReducer(reduceSelection, page.url, (url) => {
    const wanted = selectParam(url)
    return wanted !== null && ordered.includes(wanted) ? selectOnly(wanted) : emptySelection
  })
  const [dialog, dispatchDialog] = useReducer(reduceDialog, noDialog)
  const isNaming = useStore(newFolder) !== null
  const hasTask = isNaming || dialog.kind === 'purge' || dialog.kind === 'emptyTrash'
  const closeDialog = () => dispatchDialog({ type: 'close', dialog })
  const selection = prune(rawSelection, new Set(ordered))
  const selected = entries.filter((entry) => selection.ids.has(entry.id))
  const detailsEntry = selected.length === 1 ? selected[0] : selected.length === 0 ? folder : null
  const canUpload = parentId !== null && folder?.canEdit !== false

  const nameField = useRef<HTMLInputElement>(null)
  const showChips = view !== 'trash' && (source.entries.length > 0 || isFiltering(filters))

  const selectEverything = () => {
    if (parentId === null) return
    void import('./selectEverything')
      .then((module) => module.selectEverything(parentId, sorting, filters, cursor))
      .then((ids) => dispatchSelection({ type: 'selectAll', ordered: ids }))
  }

  const setParams = (changes: Partial<Record<keyof ViewParams, string | number | null>>, push = false) => {
    const url = withParams(page.url, changes)
    if (push) router.push({ url, preserveScroll: true, preserveState: true })
    else router.visit(url, { replace: true, preserveScroll: true, preserveState: true, reset: ['entries'] })
  }
  const changeFilters = (next: Filters) => (parentId === null ? setRawFilters(next) : setParams(filterParams(next)))
  const changeSorting = (key: SortKey) => {
    const changed = nextSorting(sorting, key)
    setParams({ sort: changed.key, dir: changed.dir })
  }

  const context: CommandContext = {
    view,
    parentId,
    openers: page.props.openers,
    selected,
    allIds: ordered,
    openDialog: (next) => dispatchDialog({ type: 'open', dialog: next }),
    setParams,
    selectAll: (ids) => (cursor === null ? dispatchSelection({ type: 'selectAll', ordered: ids }) : selectEverything()),
    clear: () => dispatchSelection({ type: 'clear' }),
  }
  const actionContext = { view, inFolder: parentId !== null, hasApps: (entry: FileEntry) => appsFor(page.props.openers, entry).length > 0 }
  const menuFor = (target: readonly FileEntry[]) => buildMenu(availableActions(target, actionContext), t, (action) => perform(context, action, target), beginEntries(t, target))

  useHotkeys((event) => {
    if (event.key === '?' && !event.metaKey && !event.ctrlKey) {
      event.preventDefault()
      context.openDialog({ kind: 'shortcuts' })
    }
    if (isFindKey(event) && showChips && !isInDialog(event.target)) {
      flushSync(() => dispatchSelection({ type: 'clear' }))
      if (!nameField.current?.checkVisibility()) return
      nameField.current.focus()
      event.preventDefault()
    }
  })

  const dropFiles = (transfer: DataTransfer, target: FileEntry | null) => {
    const destination = target?.id ?? parentId
    if (destination === null) return
    void collectDropped(transfer).then((files) => upload(files, destination))
  }
  const dropEntries = (ids: readonly number[], target: MoveTarget) => {
    const moving = source.entries.filter((entry) => ids.includes(entry.id) && entry.id !== target.id)
    if (moving.length > 0 && parentId !== null) moveEntries(moving, parentId, target)
  }

  const viewerItems = entries.filter((entry) => !entry.isDir)
  const title = t(`nav.title.${view}`)
  const lead = crumbs.length > 0 ? (
    <Breadcrumbs
      crumbs={crumbs}
      rootLabel={t('nav.myFiles')}
      currentMenu={folder ? menuFor([folder]).filter((entry) => entry.kind === 'separator' || entry.id === 'share' || entry.id === 'details') : []}
      onDropEntries={(ids, id) => dropEntries(ids, { id, name: crumbs.find((crumb) => crumb.id === id)?.name ?? '', owner: id === crumbs[0]?.id ? page.props.me?.id : folder?.owner.id })}
    />
  ) : (
    <PageTitle className="truncate">{view === 'search' ? t('nav.title.searchFor', { q: source.query }) : title}</PageTitle>
  )
  const selectionBar = (
    <SelectionBar
      count={selected.length}
      actions={barActions(availableActions(selected, actionContext)).map((action) => ({
        id: action,
        shown: <IconButton small icon={actionIcon(action)} filled={action === 'unstar'} label={actionLabel(t, action)} onClick={() => perform(context, action, selected)} />,
      }))}
      rest={menuFor(selected)}
      onClear={() => dispatchSelection({ type: 'clear' })}
    />
  )

  return (
    <div className="flex h-full min-h-0">
      <Head title={folder && crumbs.length > 1 ? folder.name : title} />
      <div className="flex min-w-0 flex-1 flex-col">
        <Toolbar
          lead={lead}
          layout={layout}
          onLayout={(next) => writeStored(LAYOUT_KEY, next)}
          sorting={sorting}
          onSort={changeSorting}
          panelOpen={params.panel !== undefined}
          onTogglePanel={() => setParams({ panel: params.panel ? null : 'details' })}
          extra={
            view === 'trash' && entries.length > 0 ? (
              <Button variant="outlined" compact onClick={() => context.openDialog({ kind: 'emptyTrash' })}>
                {t('files.emptyTrash.title')}
              </Button>
            ) : null
          }
        />
        {selected.length > 0 ? (
          <div className="flex h-12 flex-none items-center px-4">{selectionBar}</div>
        ) : showChips ? (
          <FilterChips nameField={nameField} entries={allEntries} filters={filters} onChange={changeFilters} />
        ) : null}
        {hasTask ? (
          <Suspense fallback={null}>
            <InlineTasks dialog={dialog} parentId={parentId} onClose={closeDialog} />
          </Suspense>
        ) : null}
        <BrowserSurface
          entries={entries}
          total={source.total ?? entries.length}
          layout={layout}
          paged={parentId !== null}
          canOpen={view !== 'trash'}
          sorting={sorting}
          selection={selection}
          canDropFiles={canUpload}
          canDropEntries={parentId !== null && view !== 'trash'}
          label={title}
          editing={dialog.kind === 'rename' ? dialog.entry.id : null}
          empty={isFiltering(filters) ? <Empty icon={SearchIcon} title={t('files.filter.none')} /> : <FilesEmpty view={view} query={source.query} canUpload={canUpload} />}
          menu={menuFor(selected.length > 0 ? selected : [])}
          onSort={changeSorting}
          onSelection={dispatchSelection}
          onOpen={(entry) => perform(context, 'open', [entry])}
          onShortcut={(event) => shortcut(context, event)}
          onFilesDropped={dropFiles}
          onEntriesDropped={(ids, target) => dropEntries(ids, { ...target, owner: target.owner.id })}
          editorFor={(entry) => (dialog.kind === 'rename' && parentId !== null && dialog.entry.id === entry.id ? <Suspense fallback={entry.name}><RenameField entry={dialog.entry} parentId={parentId} onClose={closeDialog} /></Suspense> : null)}
          entryMenu={(entry) => menuFor(selection.ids.has(entry.id) ? selected : [entry])}
        />
      </div>
      {params.panel && detailsEntry ? (
        <Suspense fallback={null}>
          <DetailsPanel
          key={detailsEntry.id}
          entry={detailsEntry}
          tab={params.panel}
          onTab={(tab) => setParams({ panel: tab })}
          onClose={() => setParams({ panel: null })}
          onShare={(entry) => context.openDialog({ kind: 'share', entry })}
          />
        </Suspense>
      ) : null}
      <Suspense fallback={null}>
        {params.open ? (
          <Viewer
            items={viewerItems}
            openId={params.open}
            contentUrl={(id) => urls.content(id)}
            downloadUrl={(id) => urls.content(id, true)}
            onNavigate={(id) => setParams({ open: id })}
            onClose={() => setParams({ open: null })}
            onShare={(id) => {
              const entry = source.entries.find((candidate) => candidate.id === id)
              if (entry) context.openDialog({ kind: 'share', entry })
            }}
          />
        ) : null}
        {dialog.kind === 'shareMany' ? <BulkShareDialog entries={dialog.entries} onClose={closeDialog} /> : null}
        {dialog.kind === 'share' ? <ShareDialog entry={dialog.entry} onClose={closeDialog} /> : null}
      </Suspense>
      {dialog.kind === 'transfer' || dialog.kind === 'shortcuts' ? (
        <Suspense fallback={null}>
          <FileDialogs dialog={dialog} parentId={parentId} onClose={closeDialog} />
        </Suspense>
      ) : null}
    </div>
  )
}
