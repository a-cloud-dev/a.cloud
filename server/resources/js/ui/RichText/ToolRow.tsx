import { useRef, useState, type ReactNode } from 'react'
import { CaseSensitiveIcon, EllipsisIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { useIsPhone } from '../hooks/useMediaQuery'
import { useRovingItems } from '../hooks/useRovingItems'
import { useShrinkToFit } from '../hooks/useShrinkToFit'
import { ToolbarButton } from '../kit'
import { Menu, type MenuEntry } from '../Menu'
import { cn } from '../shadcn/utils'
import { Tool, type ToolItem } from './Tools'

type RowItem = ToolItem | { id: string; shown: ReactNode; entry?: MenuEntry }

const BUTTONS = 'button:not(:disabled)'

function entryOf(item: RowItem): MenuEntry[] {
  if ('shown' in item) return item.entry ? [item.entry] : []
  const { id, icon, label, shortcut, pressed, disabled, onClick } = item
  return [{ id, icon, label, shortcut, checked: pressed, disabled, onSelect: onClick }]
}

export function ToolRow({ items, className }: { items: readonly RowItem[]; className?: string }) {
  const t = useT()
  const phone = useIsPhone()
  const [open, setOpen] = useState(false)
  const row = useRef<HTMLDivElement>(null)
  const shown = phone && !open ? [] : items
  const folding = shown.filter((item) => !('shown' in item) || item.entry)
  const folded = useShrinkToFit(row, folding.length, shown.map((item) => item.id).join('|'))
  const away = folding.slice(folding.length - folded)
  useRovingItems(row, BUTTONS)
  return (
    <div ref={row} role="toolbar" aria-label={t('rt.toolbar')} className={cn('flex w-full min-w-0 items-center gap-0.5 [&>*]:shrink-0', className)}>
      {phone ? <ToolbarButton icon={CaseSensitiveIcon} label={t('rt.toolbar')} pressed={open} onClick={() => setOpen(!open)} /> : null}
      {shown.map((item) => (away.includes(item) ? null : 'shown' in item ? <span key={item.id} className="contents">{item.shown}</span> : <Tool key={item.id} {...item} />))}
      {away.length > 0 ? <Menu restoreFocus={false} align="end" trigger={<ToolbarButton icon={EllipsisIcon} label={t('selection.more')} />} entries={away.flatMap(entryOf)} /> : null}
    </div>
  )
}
