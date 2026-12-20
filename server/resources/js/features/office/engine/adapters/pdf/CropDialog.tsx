import { useReducer, useRef, useState, useSyncExternalStore } from 'react'
import { CropIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Dialog } from '@/ui/Dialog'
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
type EditorState = { draft: Draft | null; status: 'idle' | 'busy' | 'failed' }
type Change = { type: 'edit'; draft: Draft } | { type: 'status'; status: EditorState['status'] }

function reduce(state: EditorState, change: Change): EditorState {
  return change.type === 'edit' ? { draft: change.draft, status: 'idle' } : { ...state, status: change.status }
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
      <svg viewBox="0 0 160 160" aria-hidden="true" className="size-40 max-w-full">
        <rect x={x} y={y} width={width} height={height} className="fill-muted stroke-border" />
        <rect x={x + left} y={y + top} width={Math.max(0, width - left - right)} height={Math.max(0, height - top - bottom)} className="fill-background stroke-primary" strokeDasharray="3 2" />
      </svg>
      <figcaption className="text-center text-xs text-muted-foreground">{t(media ? 'office.pdf.cropPreview' : 'office.pdf.cropIllustration')}</figcaption>
    </figure>
  )
}

function CropDialog({ session, selection, canCrop, canReset, close, returnFocus }: {
  session: EngineSession
  selection: Selection
  canCrop: boolean
  canReset: boolean
  close: () => void
  returnFocus: () => void
}) {
  const t = useT()
  const first = selection.metrics[0]
  const [state, dispatch] = useReducer(reduce, { draft: null, status: 'idle' })
  const draft = state.draft ?? draftOf(selection.metrics.length === 1 ? first.cropInsets ?? ZERO : ZERO)
  const busy = state.status === 'busy'
  const margins = marginsOf(draft)
  const fits = margins !== null && selection.metrics.every((page) => {
    const media = dimensions(page)
    return media === null || (margins.left + margins.right < media.w && margins.top + margins.bottom < media.h)
  })
  const run = async (reset: boolean) => {
    if ((!reset && (!canCrop || !fits || !margins)) || (reset && !canReset)) return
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
    <Dialog open onOpenChange={(open) => { if (!open && !busy) close() }} title={t('editor.cmd.page.crop')} closeLabel={t('common.close')} returnFocus={returnFocus} description={t('office.pdf.cropSelection', { pages: selection.pages.map((index) => index + 1).join(', ') })} width={480} actions={
      <>
        {canReset ? <Button disabled={busy} onClick={() => void run(true)}>{t('editor.cmd.page.resetCrop')}</Button> : null}
        <Button disabled={busy} onClick={close}>{t('office.pdf.cancel')}</Button>
        <Button variant="filled" disabled={busy || !canCrop || !fits} onClick={() => void run(false)}>{t('office.pdf.applyCrop')}</Button>
      </>
    }>
      <div className="flex flex-col gap-3">
        <p className="text-sm text-muted-foreground">{t('office.pdf.cropUnits')}</p>
        <div className="grid items-center gap-3 sm:grid-cols-2">
          <Preview page={first} margins={fits && margins ? margins : ZERO} />
          <div className="grid grid-cols-2 gap-3">
            {EDGES.map((edge) => <TextField key={edge} name={edge} label={t(`office.pdf.cropEdge.${edge}`)} type="number" min={0} step="any" inputMode="decimal" disabled={busy || !canCrop} value={draft[edge]} onChange={(event) => dispatch({ type: 'edit', draft: { ...draft, [edge]: event.target.value } }) } />)}
          </div>
        </div>
        {!fits ? <Callout tone="warning">{t('office.pdf.cropInvalid')}</Callout> : null}
        {state.status === 'failed' ? <Callout tone="warning">{t('office.pdf.cropFailed')}</Callout> : null}
        <Callout tone="warning">{t('office.pdf.cropNotRedaction')}</Callout>
      </div>
    </Dialog>
  )
}

export function CropTools({ session, view, readOnly, selected }: { session: EngineSession; view: PdfView; readOnly: boolean; selected: number[] }) {
  const t = useT()
  const trigger = useRef<HTMLButtonElement>(null)
  const [selection, select] = useState<Selection | null>(null)
  const [loading, setLoading] = useState(false)
  const commands = useSyncExternalStore(session.subscribe, session.commands)
  const crop = commands.find((command) => command.id === 'page.crop')
  const reset = commands.find((command) => command.id === 'page.resetCrop')
  if (readOnly || !crop?.enabled) return null
  const open = async () => {
    if (loading || selected.length === 0) return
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
  return (
    <>
      <ToolbarButton ref={trigger} label={t('editor.cmd.page.crop')} text={t('office.pdf.cropShort')} icon={CropIcon} disabled={selected.length === 0} aria-busy={loading} onClick={() => void open()} />
      {selection ? <CropDialog session={session} selection={selection} canCrop={crop.enabled} canReset={reset?.enabled === true} close={() => select(null)} returnFocus={() => trigger.current?.focus()} /> : null}
    </>
  )
}
