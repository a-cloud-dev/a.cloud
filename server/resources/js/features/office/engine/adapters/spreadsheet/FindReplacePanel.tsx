import { useReducer, useSyncExternalStore } from 'react'
import { ArrowDownIcon, ArrowUpIcon, XIcon } from 'lucide-react'
import { Button, IconButton } from '@/ui/Button'
import { Checkbox, TextField } from '@/ui/Fields'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { SidePanelSheet } from '@/ui/editor/chrome/SidePanel'
import { ResizablePane } from '@/ui/ResizablePane'
import { useT } from '@/i18n'
import type { AdapterContext } from '@/ui/editor/adapter'
import { recordOf } from '@/ui/editor/model/formatState'
import { goTo } from './edit'
import { findScope, replaceInScope, sameFindScope } from './find'

type Props = AdapterContext & { panel: string; onClose: () => void }

export const GRID_FIND = 'grid-find'
export const GRID_REPLACE = 'grid-replace'

type Form = {
  what: string
  replacement: string
  matchCase: boolean
  wholeCell: boolean
  scope: ReturnType<typeof findScope>
  hits: string[] | null
  index: number
  busy: boolean
  feedback: string
}

const EMPTY_RESULTS = { scope: null, hits: null, index: -1, feedback: '' }
const INITIAL: Form = { what: '', replacement: '', matchCase: false, wholeCell: false, busy: false, ...EMPTY_RESULTS }

function merge(state: Form, change: Partial<Form>): Form {
  return { ...state, ...change }
}

export function FindReplacePanel({ session, panel, readOnly, collab, onClose }: Props) {
  const t = useT()
  const narrow = useIsPhone()
  useSyncExternalStore(session.subscribe, session.getVersion, session.getVersion)
  const [{ what, replacement, matchCase, wholeCell, hits, scope, index, busy, feedback }, patch] = useReducer(merge, INITIAL)
  const replaceMode = panel === GRID_REPLACE && !readOnly && !collab
  const options = { what, matchCase, wholeCell, within: 'sheet', all: true } as const
  const title = t(replaceMode ? 'sheets.find.title' : 'editor.find.title')
  const current = sameFindScope(scope, findScope(session))
  const count = current ? hits?.length ?? 0 : 0

  const search = async () => {
    await session.settled()
    const searched = findScope(session)
    const result = recordOf(await session.query('edit.find', options))
    if (!sameFindScope(searched, findScope(session))) {
      patch(EMPTY_RESULTS)
      return []
    }
    const matches = Array.isArray(result.results)
      ? result.results.flatMap((entry: unknown) => {
        const cell = recordOf(entry).cell
        return typeof cell === 'string' ? [cell] : []
      })
      : []
    patch({ hits: matches, scope: searched })
    return matches
  }

  const perform = async (direction: 1 | -1, replace = false) => {
    if (!what || busy || (replace && (!replaceMode || !count))) return
    patch({ busy: true, feedback: '' })
    try {
      if (replace) {
        const replaced = await replaceInScope(session, scope, options, replacement)
        if (replaced === null) {
          patch({ ...EMPTY_RESULTS, feedback: t('office.grid.findFailed') })
          return
        }
        await search()
        patch({ index: -1, feedback: t('sheets.find.replaced', { n: replaced }) })
        return
      }
      const matches = await search()
      if (matches.length) {
        const previous = !current || hits?.[index] === undefined ? -1 : matches.indexOf(hits[index])
        const next = previous < 0 ? (direction === 1 ? 0 : matches.length - 1) : (previous + direction + matches.length) % matches.length
        if (await goTo(session, matches[next])) patch({ index: next })
      } else {
        patch({ index: -1 })
      }
    } catch {
      patch({ ...EMPTY_RESULTS, feedback: t('office.grid.findFailed') })
    } finally {
      patch({ busy: false })
    }
  }

  const pane = (
    <ResizablePane disabled={narrow} storageKey="grid-find" side="right" defaultWidth={304} minWidth={256} maxWidth={420} data-testid="grid-find-panel" aria-label={title} className="min-h-0 gap-3 overflow-y-auto border-l border-border bg-background p-3" onKeyDown={(event) => {
      if (event.key === 'Escape') { event.stopPropagation(); onClose() }
    }}>
      <div className="flex items-center justify-between">
        <h2 className="text-base font-semibold">{title}</h2>
        <IconButton small icon={XIcon} label={t('sheets.find.close')} onClick={onClose} />
      </div>
      <p className="text-sm text-muted-foreground">{t('office.grid.findScope')}</p>
      <TextField autoFocus label={t('sheets.find.find')} value={what} readOnly={busy} onChange={(event) => {
        patch({ what: event.target.value, ...EMPTY_RESULTS })
      }} onKeyDown={(event) => {
        if (event.key === 'Enter') { event.preventDefault(); void perform(event.shiftKey ? -1 : 1) }
      }} />
      {replaceMode ? <TextField label={t('sheets.find.replace')} value={replacement} readOnly={busy} onChange={(event) => {
        patch({ replacement: event.target.value, feedback: '' })
      }} /> : null}
      <Checkbox label={t('sheets.find.matchCase')} checked={matchCase} disabled={busy} onChange={(event) => { patch({ matchCase: event.target.checked, ...EMPTY_RESULTS }) }} />
      <Checkbox label={t('sheets.find.whole')} checked={wholeCell} disabled={busy} onChange={(event) => { patch({ wholeCell: event.target.checked, ...EMPTY_RESULTS }) }} />
      <div className="flex items-center gap-1">
        <IconButton small icon={ArrowUpIcon} label={t('sheets.find.previous')} disabled={!what || busy} onClick={() => void perform(-1)} />
        <IconButton small icon={ArrowDownIcon} label={t('sheets.find.next')} disabled={!what || busy} onClick={() => void perform(1)} />
        <p role="status" className="ml-1 text-sm text-muted-foreground">{feedback || (!current || hits === null ? '' : count === 0 ? t('sheets.find.noMatch') : t('sheets.find.count', { n: count }))}</p>
      </div>
      {replaceMode ? <Button variant="outlined" compact disabled={busy || count === 0} onClick={() => void perform(1, true)}>{t('sheets.find.replaceAll')}</Button> : null}
    </ResizablePane>
  )
  return narrow ? <SidePanelSheet label={title} open onOpenChange={(open) => { if (!open) onClose() }}>{pane}</SidePanelSheet> : pane
}
