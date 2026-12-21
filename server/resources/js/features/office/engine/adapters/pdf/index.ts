import type { EditorAdapter } from '@/ui/editor/adapter'
import { Redo2Icon, Undo2Icon } from 'lucide-react'
import { ICONS } from './icons'
import { PHONE_CROP_PANEL } from './CropPanel'
import { PdfRibbonActions } from './PdfRibbonActions'
import { PdfCanvas } from './PdfCanvas'
import { Rail } from './Rail'
import { Status } from './Status'

export const pdfAdapter: EditorAdapter = {
  kind: 'pdf',
  queries: {},
  tabs: ['Home', 'Comment', 'Forms', 'Pages', 'Redact'],
  compactTabs: true,
  quick: [
    { id: 'edit.undo', icon: Undo2Icon },
    { id: 'edit.redo', icon: Redo2Icon },
  ],
  icons: ICONS,
  zoom: { min: 0.4, max: 3, steps: [0.4, 0.5, 0.75, 1, 1.25, 1.5, 2, 3], initial: 1, phone: 0.4 },
  checked: () => undefined,
  panelCommands: {
    'find.search': 'find',
    'annot.note': 'tool:note',
    'annot.freetext': 'tool:freetext',
    'annot.ink': 'tool:ink',
    'annot.rectangle': 'tool:rectangle',
    'annot.oval': 'tool:oval',
    'annot.line': 'tool:line',
    'redact.mark': 'tool:redact',
  },
  tabExtras: {},
  extraWidth: 0,
  focusedNarrowPanel: PHONE_CROP_PANEL,
  context: ['edit.copy', 'annot.highlight', 'annot.underline', 'annot.strikeout'],
  Canvas: PdfCanvas,
  RibbonActions: PdfRibbonActions,
  Rail,
  Status,
}
