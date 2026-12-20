import { createPortal } from 'react-dom'
import type { AdapterContext } from '@/ui/editor/adapter'
import { useNarrow } from '@/ui/editor/chrome/SidePanel'
import { ContentTextTool } from './ContentTextDialog'
import { PHONE_CROP_PANEL, useCropMode } from './CropPanel'
import { OcrCopyTool } from './OcrCopy'
import { compactCropHost } from './cropDrag'
import { usePdfView } from './usePdfView'

function CompactCrop({ session, readOnly, setPanel }: AdapterContext) {
  const view = usePdfView(session)
  const selected = view.selectedPages.filter((index) => index >= 0 && index < view.pages.length)
  const crop = useCropMode({ session, view, readOnly, selected, narrow: true, compact: true, focus: (open) => setPanel?.(open ? PHONE_CROP_PANEL : null) })
  const host = crop.panel ? compactCropHost(session) : null
  return <>{crop.action}{host ? createPortal(crop.panel, host) : null}</>
}

export function PdfRibbonActions(context: AdapterContext) {
  const narrow = useNarrow()
  return <><ContentTextTool {...context} />{narrow && !context.readOnly ? <CompactCrop {...context} /> : null}<OcrCopyTool {...context} /></>
}
