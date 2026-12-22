import { useSyncExternalStore } from 'react'
import { useLabels } from '../labels'
import type { TextEngine } from '../engine/TextEngine'
import { OutsideHandles } from './OutsideHandles'
import { ResizeHandles } from './ResizeHandles'
import { TableBar } from './TableBar'

type Props = { engine: TextEngine }

export function TableControls({ engine }: Props) {
  const t = useLabels()
  const layout = useSyncExternalStore(engine.subscribe, engine.getTableLayout, engine.getTableLayout)
  if (!layout) return null
  return (
    <div className="pointer-events-none absolute inset-0 *:pointer-events-auto">
      <ResizeHandles engine={engine} layout={layout} label={(key) => (key === 'column' ? t('table.resizeColumn') : t('table.resizeRow'))} />
      <OutsideHandles engine={engine} layout={layout} />
      <TableBar engine={engine} layout={layout} />
    </div>
  )
}
