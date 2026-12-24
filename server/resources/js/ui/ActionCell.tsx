import type { ReactNode } from 'react'
import { EllipsisVerticalIcon } from 'lucide-react'
import { IconButton } from './Button'
import { useIsNarrowTable } from './hooks/useMediaQuery'
import type { LucideIcon } from './Icon'
import { Menu } from './Menu'
import { TableCell, TableHead } from './shadcn/table'
import { cn } from './shadcn/utils'

const PINNED = 'max-[600px]:sticky max-[600px]:right-0 max-[600px]:z-[1] max-[600px]:border-l max-[600px]:border-border'
const HELD = 'max-[600px]:w-12 max-[600px]:bg-card group-hover:max-[600px]:bg-sidebar group-data-[state=selected]:max-[600px]:bg-selected'

export function ActionHead({ className, width, narrow, label }: { className?: string; width?: number; narrow?: boolean; label?: string }) {
  return (
    <TableHead style={{ width }} className={cn(className, narrow && 'px-2', PINNED, 'max-[600px]:bg-background')}>
      {label ? <span className="sr-only">{label}</span> : null}
    </TableHead>
  )
}

export function ActionCell({ className, children }: { className?: string; children: ReactNode }) {
  return (
    <TableCell data-pinned className={cn(className, PINNED, HELD)}>
      {children}
    </TableCell>
  )
}

type RowButton = { id: string; label: string; icon: LucideIcon; danger?: boolean; onSelect: () => void }

export function RowButtons({ label, buttons }: { label: string; buttons: readonly RowButton[] }) {
  const narrow = useIsNarrowTable()
  if (narrow && buttons.length > 1) return <Menu align="end" trigger={<IconButton tip={false} icon={EllipsisVerticalIcon} label={label} />} entries={[...buttons]} />
  return buttons.map((button) => <IconButton key={button.id} icon={button.icon} label={button.label} onClick={button.onSelect} />)
}
