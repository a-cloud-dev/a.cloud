import { useState, useSyncExternalStore } from 'react'
import { LoaderCircleIcon, ScanTextIcon } from 'lucide-react'
import { havePdfOcrAssets } from '@/http/pdfOcrAssets'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import type { OcrLanguage } from './ocr'
import { useLocale, useT } from '@/i18n'
import { ToolbarButton } from '@/ui/kit'
import type { AdapterContext } from '@/ui/editor/adapter'
import { downloadBase64 } from './files'
import { asScanRaster, asSearchableCopy, canMakeSearchableCopy, SCAN_RASTER, SEARCHABLE_COPY, searchableName } from './ocr'
import { ocrAssetsInstalled, recognizePdf } from './ocrWorker'

type State = { phase: 'idle' | 'preparing' | 'finishing' | 'empty' | 'stale' | 'failed'; progress?: never }
  | { phase: 'recognizing'; progress: number }
  | { phase: 'done'; count: number }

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
      const raster = asScanRaster(await session.query(SCAN_RASTER))
      if (session.state().revision !== revision) { set({ phase: 'stale' }); return }
      if (!raster || raster.revision !== revision) { set({ phase: 'failed' }); return }
      const { png, width, height } = raster
      const words = await recognizePdf(png, width, height, languages, (fraction) => {
        set({ phase: 'recognizing', progress: Math.max(0, Math.min(100, Math.round(fraction * 100))) })
      })
      if (session.state().revision !== revision || !canMakeSearchableCopy(session.commands(), readOnly, collab)) { set({ phase: 'stale' }); return }
      if (words.length === 0) { set({ phase: 'empty' }); return }
      set({ phase: 'finishing' })
      const copy = asSearchableCopy(await session.query(SEARCHABLE_COPY, { width, height, revision, words }))
      if (session.state().revision !== revision) { set({ phase: 'stale' }); return }
      if (!copy) { set({ phase: 'failed' }); return }
      downloadBase64(copy.bytes, searchableName(fileName))
      set({ phase: 'done', count: copy.words })
    } catch {
      set({ phase: 'failed' })
    }
  }

  const message = state.phase === 'idle' ? '' : t(`office.pdf.ocr.${state.phase}`, {
    progress: state.phase === 'recognizing' ? state.progress : 0,
    n: state.phase === 'done' ? state.count : 0,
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
