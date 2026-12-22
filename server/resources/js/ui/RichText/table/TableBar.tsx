import { useSyncExternalStore, type ReactElement } from 'react'
import { deleteTable, mergeCells, splitCell } from 'prosemirror-tables'
import { MergeIcon, SplitIcon, TrashIcon } from 'lucide-react'
import { Frame } from '../../Box'
import { glyph, type LucideIcon } from '../../Icon'
import { ToolbarDivider } from '../../ToolbarDivider'
import { ToolbarButton } from '../../kit'
import { useLabels } from '../labels'
import type { TextEngine } from '../engine/TextEngine'
import { HeaderRowIcon } from './HeaderRowIcon'
import type { TableLayout } from './layout'
import { CellAlign, CellColor } from './CellTools'
import { TableStylePicker } from './TableStylePicker'
import { selectedCells, tableAt, toggleHeaderRow } from './tableOps'

const BAR_HEIGHT = 62

type ToolProps = { icon: LucideIcon | ReactElement; label: string; pressed?: boolean; disabled?: boolean; onClick: () => void }

function Tool({ icon, ...rest }: ToolProps) {
  return <ToolbarButton tabIndex={-1} icon={<>{glyph(icon, 16)}</>} {...rest} />
}

export function TableBar({ engine, layout }: { engine: TextEngine; layout: TableLayout }) {
  const t = useLabels()
  const state = useSyncExternalStore(engine.subscribe, engine.getState, engine.getState)
  const cell = selectedCells(state)[0]
  const background = typeof cell?.node.attrs.background === 'string' ? cell.node.attrs.background : null
  const header = tableAt(state)?.node.firstChild?.attrs.header === true
  const top = layout.top >= BAR_HEIGHT ? layout.top - BAR_HEIGHT : layout.top + layout.height + 8
  return (
    <Frame tone="elevated" role="toolbar" aria-label={t('table')} className="absolute z-3 flex items-center gap-0.5 p-1" style={{ left: layout.left, top }}>
      <CellColor engine={engine} value={background} />
      <CellAlign engine={engine} value={cell?.node.attrs.vAlign} />
      <ToolbarDivider />
      <Tool icon={MergeIcon} label={t('table.merge')} disabled={!mergeCells(state)} onClick={() => void engine.exec(mergeCells)} />
      <Tool icon={SplitIcon} label={t('table.unmerge')} disabled={!splitCell(state)} onClick={() => void engine.exec(splitCell)} />
      <Tool icon={<HeaderRowIcon />} label={t('table.headerRow')} pressed={header} onClick={() => void engine.exec(toggleHeaderRow())} />
      <TableStylePicker engine={engine} />
      <ToolbarDivider />
      <Tool icon={TrashIcon} label={t('table.delete')} onClick={() => void engine.exec(deleteTable)} />
    </Frame>
  )
}
