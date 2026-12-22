import { ArrowDownToLineIcon, ArrowUpToLineIcon, FoldVerticalIcon, PaintBucketIcon } from 'lucide-react'
import { Icon } from '../../Icon'
import { Menu, type MenuEntry } from '../../Menu'
import { ColorButton, ToolbarButton } from '../../kit'
import { useLabels } from '../labels'
import type { TextEngine } from '../engine/TextEngine'
import { setCellBackground, setCellVAlign } from './tableOps'

export function CellColor({ engine, value }: { engine: TextEngine; value: string | null }) {
  const t = useLabels()
  return (
    <ColorButton
      label={t('table.cellColor')}
      icon={PaintBucketIcon}
      value={value}
      texts={{ reset: t('picker.none'), document: t('picker.document'), custom: t('picker.custom'), add: t('picker.add') }}
      onPick={(color) => void engine.exec(setCellBackground(color))}
    />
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
  return <Menu restoreFocus={false} trigger={<ToolbarButton tabIndex={-1} label={t('table.valign')} menu icon={current.icon} />} entries={entries} />
}
