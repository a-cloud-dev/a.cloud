import { Redo2Icon, Undo2Icon } from 'lucide-react'
import type { EditorAdapter } from '@/ui/editor/adapter'
import { ICONS } from './icons'
import { SlideCanvas } from './SlideCanvas'
import { SlideSorter, SLIDE_SORTER } from './SlideSorter'
import { SlideRail } from './SlideRail'
import { DrawControls } from './DrawControls'
import { PresentControls } from './PresentControls'
import { Status } from './Status'

export const presentationAdapter: EditorAdapter = {
  kind: 'presentation',
  queries: {},
  tabs: ['Home', 'Insert', 'Design', 'Shape Format', 'View'],
  quick: [
    { id: 'edit.undo', icon: Undo2Icon },
    { id: 'edit.redo', icon: Redo2Icon },
  ],
  icons: ICONS,
  zoom: { min: 0.5, max: 2, steps: [0.5, 0.75, 1, 1.25, 1.5, 2], initial: 1, phone: 1 },
  checked: () => undefined,
  tabExtras: { Insert: DrawControls, View: PresentControls },
  extraWidth: 232,
  panelCommands: {},
  context: ['edit.cut', 'edit.copy', 'edit.paste', 'edit.duplicate', 'edit.delete'],
  Canvas: SlideCanvas,
  CanvasPanel: { id: SLIDE_SORTER, Component: SlideSorter },
  Rail: SlideRail,
  Status,
}
