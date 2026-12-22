import type { ComponentProps, MouseEvent } from 'react'
import { ArrowDownIcon, ArrowUpIcon, ChevronRightIcon, StarIcon } from 'lucide-react'
import { Button, IconButton } from './Button'
import { cn } from './shadcn/utils'

type Press = (event: MouseEvent<HTMLButtonElement>) => void

export function StarButton({ starred, label, onClick }: { starred: boolean; label: string; onClick: Press }) {
  return <IconButton small icon={StarIcon} filled={starred} tone={starred ? 'favorite' : 'default'} label={label} aria-pressed={starred} onClick={onClick} />
}

export function SortButton({ label, direction, end = false, onClick }: { label: string; direction: 'asc' | 'desc' | null; end?: boolean; onClick: Press }) {
  const arrow = direction === null ? undefined : direction === 'asc' ? ArrowUpIcon : ArrowDownIcon
  return (
    <Button compact variant="quiet" flush tone={direction === null ? 'muted' : 'default'} className="text-xs" {...(end ? { endIcon: arrow } : { icon: arrow })} onClick={onClick}>
      {label}
    </Button>
  )
}

type ExpandProps = Omit<ComponentProps<typeof IconButton>, 'icon' | 'className' | 'small'> & { open: boolean; dense?: boolean }

export function ExpandButton({ open, dense = false, ...rest }: ExpandProps) {
  return <IconButton small icon={ChevronRightIcon} aria-expanded={open} className={cn('transition-transform duration-100', dense && 'size-5 text-subtle', open && 'rotate-90')} {...rest} />
}

export function HotspotButton({ label, open, onClick }: { label: string; open: boolean; onClick: Press }) {
  return <button type="button" data-slot="hotspot-button" aria-label={label} aria-pressed={open} onClick={onClick} className="absolute inset-0 cursor-pointer rounded-sm outline-none hover:ring-1 hover:ring-border focus-visible:ring-2 focus-visible:ring-ring/40 aria-pressed:ring-1 aria-pressed:ring-primary" />
}
