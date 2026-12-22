import { useState } from 'react'
import { ArrowDownToLineIcon, ArrowUpToLineIcon, FoldVerticalIcon, PaintBucketIcon } from 'lucide-react'
import { Icon } from '../../Icon'
import { Menu, type MenuEntry } from '../../Menu'
import { cn } from '../../cn'
import { ColorPicker, Surface, ToolbarButton } from '../../kit'
import { useLabels } from '../labels'
import type { TextEngine } from '../engine/TextEngine'
import { setCellBackground, setCellVAlign } from './tableOps'

export function CellColor({ engine, value }: { engine: TextEngine; value: string | null }) {
  const t = useLabels()
  const [anchor, setAnchor] = useState<HTMLElement | null>(null)
  const icon = (
    <span className="relative flex">
      <Icon icon={PaintBucketIcon} size={18} />
      <span className={cn('absolute inset-x-0.5 -bottom-0.5 h-1 rounded-sm', value === null && 'border border-border')} style={value === null ? undefined : { backgroundColor: value }} />
    </span>
  )
  return (
    <>
      <ToolbarButton tabIndex={0} label={t('table.cellColor')} menu aria-haspopup="true" icon={icon} onClick={(event) => setAnchor(event.currentTarget)} />
      <Surface open={anchor !== null} anchor={anchor} onClose={() => setAnchor(null)} label={t('table.cellColor')} restoreFocus={false}>
        <ColorPicker
          value={value}
          resetLabel={t('picker.none')}
          documentLabel={t('picker.document')}
          customLabel={t('picker.custom')}
          addLabel={t('picker.add')}
          onPick={(color) => {
            setAnchor(null)
            engine.exec(setCellBackground(color))
          }}
        />
      </Surface>
    </>
  )
}

const ALIGNMENTS = [
  { id: 'top', label: 'table.alignTop', icon: ArrowUpToLineIcon },
  { id: 'center', label: 'table.alignMiddle', icon: FoldVerticalIcon },
  { id: 'bottom', label: 'table.alignBottom', icon: ArrowDownToLineIcon },
] as const

export function CellAlign({ engine, value }: { engine: TextEngine; value: unknown }) {
  const t = useLabels()
  const current = ALIGNMENTS.find((entry) => entry.id === value) ?? ALIGNMENTS[0]
  const entries: MenuEntry[] = ALIGNMENTS.map((entry) => ({
    id: entry.id,
    label: t(entry.label),
    icon: <Icon icon={entry.icon} size={18} />,
    checked: entry === current ? true : undefined,
    onSelect: () => void engine.exec(setCellVAlign(entry.id)),
  }))
  return <Menu restoreFocus={false} trigger={<ToolbarButton tabIndex={-1} label={t('table.valign')} menu icon={<Icon icon={current.icon} size={18} />} />} entries={entries} />
}
