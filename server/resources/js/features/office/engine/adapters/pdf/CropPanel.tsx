import { useId, useReducer, useRef, useState, useSyncExternalStore } from 'react'
import { CropIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { TextField } from '@/ui/Fields'
import { ToolbarButton } from '@/ui/kit'
import type { EngineSession } from '@/ui/editor/engine/session'
import { runCommand } from '@/ui/editor/model/run'
import type { CropInsets, PdfPage, PdfView } from './types'
import { isPdfView } from './usePdfView'

const EDGES = ['top', 'left', 'right', 'bottom'] as const
const GEOMETRY = { includeCropGeometry: true }
const ZERO: CropInsets = { top: 0, left: 0, right: 0, bottom: 0 }

type Draft = Record<keyof CropInsets, string>
type EditorState = { draft: Draft | null; reset: boolean; status: 'idle' | 'busy' | 'failed' }
type Change = { type: 'edit'; draft: Draft } | { type: 'reset' } | { type: 'status'; status: EditorState['status'] }

function reduce(state: EditorState, change: Change): EditorState {
  if (change.type === 'edit') return { draft: change.draft, reset: false, status: 'idle' }
  if (change.type === 'reset') return { draft: draftOf(ZERO), reset: true, status: 'idle' }
  return { ...state, status: change.status }
}

type Selection = { pages: number[]; metrics: PdfPage[]; revision: number }

function draftOf(insets: CropInsets): Draft {
  return { top: String(insets.top), left: String(insets.left), right: String(insets.right), bottom: String(insets.bottom) }
}

function dimensions(page: PdfPage): { w: number; h: number } | null {
  return page.mediaW !== undefined && page.mediaH !== undefined && page.mediaW > 0 && page.mediaH > 0 ? { w: page.mediaW, h: page.mediaH } : null
}

function marginsOf(draft: Draft): CropInsets | null {
  const values = { top: Number(draft.top), left: Number(draft.left), right: Number(draft.right), bottom: Number(draft.bottom) }
  return EDGES.every((edge) => draft[edge].trim() !== '' && Number.isFinite(values[edge]) && values[edge] >= 0) ? values : null
}

function Preview({ page, margins }: { page: PdfPage; margins: CropInsets }) {
  const t = useT()
  const media = dimensions(page)
  const { w, h } = media ?? { w: 612, h: 792 }
  const scale = Math.min(140 / w, 144 / h)
  const width = w * scale
  const height = h * scale
  const x = (160 - width) / 2
  const y = (160 - height) / 2
  const left = margins.left * scale
  const right = margins.right * scale
  const top = margins.top * scale
  const bottom = margins.bottom * scale
  return (
    <figure className="flex flex-col items-center gap-1">
      <svg viewBox="0 0 160 160" aria-hidden="true" className="size-28 max-w-full">
        <rect x={x} y={y} width={width} height={height} className="fill-muted stroke-border" />
        <rect x={x + left} y={y + top} width={Math.max(0, width - left - right)} height={Math.max(0, height - top - bottom)} className="fill-background stroke-primary" strokeDasharray="3 2" />
      </svg>
      <figcaption className="text-center text-xs text-muted-foreground">{t(media ? 'office.pdf.cropPreview' : 'office.pdf.cropIllustration')}</figcaption>
    </figure>
  )
}

function focusHeading(heading: HTMLHeadingElement | null) {
  heading?.focus({ preventScroll: true })
}

function CropPanel({ session, selection, canCrop, canReset, close, panelId }: {
  session: EngineSession
  selection: Selection
  canCrop: boolean
  canReset: boolean
  close: () => void
  panelId: string
}) {
  const t = useT()
  const headingId = useId()
  const first = selection.metrics[0]
  const [state, dispatch] = useReducer(reduce, { draft: null, reset: false, status: 'idle' })
  const draft = state.draft ?? draftOf(selection.metrics.length === 1 ? first.cropInsets ?? ZERO : ZERO)
  const busy = state.status === 'busy'
  const margins = marginsOf(draft)
  const fits = margins !== null && selection.metrics.every((page) => {
    const media = dimensions(page)
    return media === null || (margins.left + margins.right < media.w && margins.top + margins.bottom < media.h)
  })
  const canApply = state.reset ? canReset : canCrop && fits
  const run = async () => {
    if (busy || !canApply || !margins) return
    const reset = state.reset
    if (session.state().revision !== selection.revision) {
      dispatch({ type: 'status', status: 'failed' })
      return
    }
    dispatch({ type: 'status', status: 'busy' })
    const done = await runCommand(session, reset ? 'page.resetCrop' : 'page.crop', reset ? { pages: selection.pages } : { pages: selection.pages, margins }).catch(() => false)
    if (done) close()
    else dispatch({ type: 'status', status: 'failed' })
  }
  return (
    <form
      id={panelId}
      aria-labelledby={headingId}
      aria-busy={busy}
      data-testid="pdf-crop-panel"
      className="min-h-0 flex-1 space-y-3 overflow-y-auto px-3 py-3"
      onSubmit={(event) => {
        event.preventDefault()
        void run()
      }}
      onKeyDown={(event) => {
        if (event.key !== 'Escape') return
        event.preventDefault()
        event.stopPropagation()
        if (!busy) close()
      }}
    >
      <div>
        <h3 id={headingId} ref={focusHeading} tabIndex={-1} className="text-sm font-medium outline-none">{t('editor.cmd.page.crop')}</h3>
        <p className="mt-1 text-xs text-muted-foreground">{t('office.pdf.cropSelection', { pages: selection.pages.map((index) => index + 1).join(', ') })}</p>
      </div>
      <Preview page={first} margins={fits && margins ? margins : ZERO} />
      <p className="text-xs text-muted-foreground">{t('office.pdf.cropUnits')}</p>
      <div className="grid grid-cols-2 gap-2">
        {EDGES.map((edge) => <TextField key={edge} name={edge} label={t(`office.pdf.cropEdge.${edge}`)} type="number" min={0} step="any" inputMode="decimal" disabled={busy || !canCrop} value={draft[edge]} onChange={(event) => dispatch({ type: 'edit', draft: { ...draft, [edge]: event.target.value } })} />)}
      </div>
      {!fits ? <Callout tone="warning">{t('office.pdf.cropInvalid')}</Callout> : null}
      {state.status === 'failed' ? <Callout tone="warning">{t('office.pdf.cropFailed')}</Callout> : null}
      <div className="grid grid-cols-2 gap-2">
        <Button compact disabled={busy} onClick={close}>{t('office.pdf.cancel')}</Button>
        <Button compact type="submit" variant="filled" disabled={busy || !canApply}>{t('office.pdf.applyCrop')}</Button>
        {canReset ? <Button compact className="col-span-2 aria-pressed:bg-selected" aria-pressed={state.reset} disabled={busy} onClick={() => dispatch({ type: 'reset' })}>{t('editor.cmd.page.resetCrop')}</Button> : null}
      </div>
      <p className="text-xs text-muted-foreground">{t('office.pdf.cropNotRedaction')}</p>
    </form>
  )
}

export function useCropMode({ session, view, readOnly, selected }: { session: EngineSession; view: PdfView; readOnly: boolean; selected: number[] }) {
  const t = useT()
  const panelId = useId()
  const trigger = useRef<HTMLButtonElement>(null)
  const [selection, select] = useState<Selection | null>(null)
  const [loading, setLoading] = useState(false)
  const commands = useSyncExternalStore(session.subscribe, session.commands)
  const crop = commands.find((command) => command.id === 'page.crop')
  const reset = commands.find((command) => command.id === 'page.resetCrop')
  if (readOnly || !crop?.enabled) return { action: null, panel: null }
  const open = async () => {
    if (selection || loading || selected.length === 0) return
    const revision = session.state().revision
    setLoading(true)
    try {
      const geometry = await session.window(GEOMETRY).catch(() => null)
      if (revision !== session.state().revision) return
      const pages = isPdfView(geometry) ? geometry.pages : view.pages
      select({ pages: selected, metrics: selected.map((index) => pages[index] ?? view.pages[index]), revision })
    } finally {
      session.forgetWindow(GEOMETRY)
      setLoading(false)
    }
  }
  const close = () => {
    select(null)
    trigger.current?.focus({ preventScroll: true })
  }
  return {
    action: <ToolbarButton ref={trigger} label={t('editor.cmd.page.crop')} text={t('office.pdf.cropShort')} icon={CropIcon} disabled={selected.length === 0} pressed={selection !== null} aria-expanded={selection !== null} aria-controls={selection ? panelId : undefined} aria-busy={loading} onClick={() => void open()} />,
    panel: selection ? <CropPanel session={session} selection={selection} canCrop={crop.enabled} canReset={reset?.enabled === true} close={close} panelId={panelId} /> : null,
  }
}
