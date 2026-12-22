import type { ComponentType } from 'react'
import type { LucideIcon } from 'lucide-react'
import type { EngineSession } from './engine/session'
import type { EngineKind } from './engine/types'
import type { ScrollBox } from '@/ui/hooks/useScrollBox'
import type { FormatState, Queries } from './model/formatState'

export type ToolSpec = { id: string; icon: LucideIcon }

export type AdapterContext = {
  session: EngineSession
  readOnly: boolean
  collab: boolean
  format: FormatState
  viewport: { zoom: number; css: number; box: ScrollBox; page: number }
  panel?: string | null
  setPanel?: (panel: string | null) => void
}

export type Zoom = { min: number; max: number; steps: readonly number[]; initial: number; phone: number }

export type PanelChord = Pick<KeyboardEvent, 'code' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey'>

export type EditorAdapter = {
  kind: EngineKind
  queries: Queries
  tabs: readonly string[]
  ribbonSubgroups?: readonly string[]
  groupOrder?: Readonly<Record<string, readonly string[]>>
  quick: readonly ToolSpec[]
  floating?: readonly string[]
  icons: Readonly<Record<string, LucideIcon>>
  zoom: Zoom
  checked: (format: FormatState, id: string) => boolean | undefined
  Canvas?: ComponentType<AdapterContext>
  CanvasPanel?: { id: string; Component: ComponentType<AdapterContext & { onClose: () => void }> }
  Status?: ComponentType<AdapterContext>
  Header?: ComponentType<AdapterContext>
  Rail?: ComponentType<AdapterContext>
  Panel?: ComponentType<AdapterContext & { panel: string; onClose: () => void }>
  tabExtras: Readonly<Record<string, ComponentType<AdapterContext>>>
  extraWidth: number
  panelCommands: Readonly<Record<string, string>>
  parameterPanels?: readonly string[]
  inputPanelShortcut?: (event: PanelChord, apple: boolean) => string | undefined
  context: readonly string[]
}

