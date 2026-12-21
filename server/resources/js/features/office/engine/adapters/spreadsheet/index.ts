import { Redo2Icon, Undo2Icon } from 'lucide-react'
import type { EditorAdapter } from '@/ui/editor/adapter'
import { CustomSortPanel, CUSTOM_SORT_PANEL } from './CustomSortPanel'
import { FormulaBar } from './FormulaBar'
import { GridCanvas } from './GridCanvas'
import { ICONS } from './icons'
import { HomeControls } from './HomeControls'
import { checked } from './state'
import { Status } from './Status'

export const spreadsheetAdapter: EditorAdapter = {
  kind: 'spreadsheet',
  queries: { cell: 'cell.get' },
  tabs: ['Home', 'Insert', 'Formulas', 'Data', 'Review', 'View'],
  groupOrder: { Home: ['Font', 'Alignment', 'Number', 'Cells', 'Clipboard', 'Editing'] },
  quick: [
    { id: 'edit.undo', icon: Undo2Icon },
    { id: 'edit.redo', icon: Redo2Icon },
  ],
  icons: ICONS,
  zoom: { min: 0.5, max: 2, steps: [0.5, 0.75, 1, 1.25, 1.5, 2], initial: 1, phone: 1 },
  checked,
  panelCommands: { 'data.sort': CUSTOM_SORT_PANEL },
  parameterPanels: ['data.sort'],
  Panel: CustomSortPanel,
  context: ['edit.cut', 'edit.copy', 'edit.paste', 'home.bold', 'home.italic', 'edit.clearContents'],
  Canvas: GridCanvas,
  Status,
  Header: FormulaBar,
  tabExtras: { Home: HomeControls },
  extraWidth: 556,
}
