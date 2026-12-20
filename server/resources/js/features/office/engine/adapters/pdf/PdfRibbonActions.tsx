import { createPortal } from 'react-dom'
import type { AdapterContext } from '@/ui/editor/adapter'
import { useNarrow } from '@/ui/editor/chrome/SidePanel'
import { ContentTextTool } from './ContentTextDialog'
import { useCropMode } from './CropPanel'
import { OcrCopyTool } from './OcrCopy'
import { usePdfView } from './usePdfView'

function CompactCrop({ session, readOnly, ribbonTask }: AdapterContext) {
  const view = usePdfView(session)
  const selected = view.selectedPages.filter((index) => index >= 0 && index < view.pages.length)
  const crop = useCropMode({ session, view, readOnly, selected, narrow: true, compact: true, setRibbonActive: ribbonTask?.setActive })
  return <>{crop.action}{crop.panel && ribbonTask?.host ? createPortal(crop.panel, ribbonTask.host) : null}</>
}

export function PdfRibbonActions(context: AdapterContext) {
  const narrow = useNarrow()
  return <><ContentTextTool {...context} />{narrow && !context.readOnly ? <CompactCrop {...context} /> : null}<OcrCopyTool {...context} /></>
}
