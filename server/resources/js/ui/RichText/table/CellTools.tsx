import { ArrowDownToLineIcon, ArrowUpToLineIcon, FoldVerticalIcon, PaintBucketIcon } from 'lucide-react'
import { Icon } from '../../Icon'
import { Menu, type MenuEntry } from '../../Menu'
import { ColorButton, ToolbarButton } from '../../kit'
import { useT } from '@/i18n'
import type { TextEngine } from '../engine/TextEngine'
import { setCellBackground, setCellVAlign } from './tableOps'

export function CellColor({ engine, value }: { engine: TextEngine; value: string | null }) {
  const t = useT()
  return (
    <ColorButton
      label={t('rt.table.cellColor')}
      icon={PaintBucketIcon}
      value={value}
      texts={{ reset: t('rt.picker.none'), document: t('rt.picker.document'), custom: t('rt.picker.custom'), add: t('rt.picker.add') }}
      onPick={(color) => void engine.exec(setCellBackground(color))}
    />
  )
}

const ALIGNMENTS = [
  { id: 'top', label: 'rt.table.alignTop', icon: ArrowUpToLineIcon },
  { id: 'center', label: 'rt.table.alignMiddle', icon: FoldVerticalIcon },
  { id: 'bottom', label: 'rt.table.alignBottom', icon: ArrowDownToLineIcon },
] as const

export function CellAlign({ engine, value }: { engine: TextEngine; value: unknown }) {
  const t = useT()
  const current = ALIGNMENTS.find((entry) => entry.id === value) ?? ALIGNMENTS[0]
  const entries: MenuEntry[] = ALIGNMENTS.map((entry) => ({
    id: entry.id,
    label: t(entry.label),
    icon: <Icon icon={entry.icon} size={18} />,
    checked: entry === current ? true : undefined,
    onSelect: () => void engine.exec(setCellVAlign(entry.id)),
  }))
  return <Menu restoreFocus={false} trigger={<ToolbarButton tabIndex={-1} label={t('rt.table.valign')} menu icon={current.icon} />} entries={entries} />
}
