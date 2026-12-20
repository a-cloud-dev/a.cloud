import { useState, useSyncExternalStore } from 'react'
import { LoaderCircleIcon, ScanTextIcon } from 'lucide-react'
import { havePdfOcrAssets } from '@/http/pdfOcrAssets'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import type { OcrLanguage, ScanPage } from './ocr'
import { useLocale, useT } from '@/i18n'
import { ToolbarButton } from '@/ui/kit'
import type { AdapterContext } from '@/ui/editor/adapter'
import { downloadBase64 } from './files'
import { asScanPlan, asScanRaster, asSearchableCopy, canMakeSearchableCopy, SCAN_PLAN, SCAN_RASTER, SEARCHABLE_COPY, searchableName } from './ocr'
import { ocrAssetsInstalled, openPdfRecognizer } from './ocrWorker'

type State = { phase: 'idle' | 'preparing' | 'finishing' | 'empty' | 'stale' | 'failed'; progress?: never }
  | { phase: 'recognizing'; progress: number; page: number; total: number }
  | { phase: 'done'; count: number; pages: number }

export function OcrCopyTool({ session, fileName, readOnly, collab }: AdapterContext) {
  const t = useT()
  const locale = useLocale()
  const commands = useSyncExternalStore(session.subscribe, session.commands)
  const [state, set] = useState<State>({ phase: 'idle' })
  const languages: OcrLanguage[] = locale === 'de' ? ['deu', 'eng'] : ['eng', 'deu']
  const supported = ocrAssetsInstalled && !session.trapped && canMakeSearchableCopy(commands, readOnly, collab)
  const ready = useAsyncResult(supported ? 'pdf-ocr' : null, (_, signal) => havePdfOcrAssets(signal), false, 0)
  if (!supported || !ready) return null

  const busy = ['preparing', 'recognizing', 'finishing'].includes(state.phase)
  const scan = async () => {
    if (busy) return
    set({ phase: 'preparing' })
    try {
      const revision = session.state().revision
      const plan = asScanPlan(await session.query(SCAN_PLAN))
      const stale = () => session.state().revision !== revision || !canMakeSearchableCopy(session.commands(), readOnly, collab)
      if (stale()) { set({ phase: 'stale' }); return }
      if (!plan || plan.revision !== revision) { set({ phase: 'failed' }); return }
      const recognizer = await openPdfRecognizer(languages)
      const pages: ScanPage[] = []
      try {
        for (const [index, page] of plan.pages.entries()) {
          if (stale()) { set({ phase: 'stale' }); return }
          const update = (fraction: number) => set({ phase: 'recognizing', page: index + 1, total: plan.pages.length,
            progress: Math.max(0, Math.min(100, Math.round(fraction * 100))) })
          update(0)
          const raster = asScanRaster(await session.query(SCAN_RASTER, { page, revision }))
          if (stale()) { set({ phase: 'stale' }); return }
          if (!raster || raster.revision !== revision || raster.page !== page) { set({ phase: 'failed' }); return }
          const words = await recognizer.scan(raster.png, raster.width, raster.height, update)
          if (words.length > 2000) { set({ phase: 'failed' }); return }
          if (words.length) pages.push({ page, width: raster.width, height: raster.height, words })
        }
      } finally {
        await recognizer.close()
      }
      if (stale()) { set({ phase: 'stale' }); return }
      if (pages.length === 0) { set({ phase: 'empty' }); return }
      set({ phase: 'finishing' })
      const copy = asSearchableCopy(await session.query(SEARCHABLE_COPY, { revision, pages }))
      if (stale()) { set({ phase: 'stale' }); return }
      if (!copy || copy.pages !== pages.length) { set({ phase: 'failed' }); return }
      downloadBase64(copy.bytes, searchableName(fileName))
      set({ phase: 'done', count: copy.words, pages: copy.pages })
    } catch {
      set({ phase: 'failed' })
    }
  }

  const phase = state.phase === 'done' && state.pages === 1 ? 'doneOne' : state.phase
  const message = phase === 'idle' ? '' : t(`office.pdf.ocr.${phase}`, {
    progress: state.phase === 'recognizing' ? state.progress : 0,
    n: state.phase === 'done' ? state.count : 0,
    page: state.phase === 'recognizing' ? state.page : 0,
    total: state.phase === 'recognizing' ? state.total : 0,
    pages: state.phase === 'done' ? state.pages : 0,
  })
  return (
    <div className="flex min-w-0 items-center gap-1">
      <span className="hidden max-w-36 truncate text-xs text-muted-foreground lg:block" aria-hidden="true" title={message}>{message}</span>
      <span className="sr-only" role="status">{message}</span>
      <ToolbarButton icon={busy ? <LoaderCircleIcon className="size-4 animate-spin motion-reduce:animate-none" /> : ScanTextIcon} label={t('office.pdf.ocr.title')} disabled={busy} aria-busy={busy}
        title={message || t('office.pdf.ocr.title')} onClick={() => void scan()} />
    </div>
  )
}
