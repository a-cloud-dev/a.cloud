import { ChevronDownIcon } from 'lucide-react'
import { cn } from '../cn'
import { Icon, type LucideIcon } from '../Icon'
import { Tooltip } from '../kit/Tooltip'
import { Menu, type MenuEntry } from '../Menu'
import { badgeText } from './actions'

export type BarSize = 'labelled' | 'icon' | 'touch'
type Tone = 'neutral' | 'active' | 'off' | 'danger'

type Props = {
  icon: LucideIcon
  label: string
  text: string
  size: BarSize
  tone?: Tone
  shortcut?: string
  pressed?: boolean
  badge?: string
  strong?: boolean
  disabled?: boolean
  onClick?: () => void
  menu?: { label: string; entries: readonly MenuEntry[] }
}

const SIZES: Record<BarSize, string> = {
  labelled: 'h-12 min-w-15 flex-col gap-0.5 px-2 text-xs',
  icon: 'size-10',
  touch: 'h-12 min-w-12 flex-1 flex-col gap-0.5 px-1 text-xs',
}

const TONES: Record<Tone, string> = {
  neutral: 'text-foreground hover:bg-accent data-[state=open]:bg-accent',
  active: 'bg-selected text-selected-foreground',
  off: 'bg-destructive/10 text-destructive hover:bg-destructive/15',
  danger: 'bg-destructive text-destructive-foreground hover:bg-destructive/90',
}

const BASE = 'relative inline-flex shrink-0 cursor-pointer items-center justify-center rounded-md font-medium whitespace-nowrap outline-none select-none focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-40'

export function BarButton({ icon, label, text, size, tone = 'neutral', shortcut, pressed, badge, strong = false, disabled, onClick, menu }: Props) {
  const button = (
    <Tooltip label={label} shortcut={shortcut} placement={size === 'labelled' ? 'bottom' : 'top'}>
      <button type="button" data-slot="bar-button" aria-label={label} aria-pressed={pressed} disabled={disabled} onClick={onClick} className={cn(BASE, SIZES[size], TONES[tone])}>
        <Icon icon={icon} size={20} />
        {size === 'icon' ? null : <span className="max-w-full truncate">{text}</span>}
        {badge ? (
          <span className={cn('pointer-events-none absolute top-0.5 left-1/2 ml-1.5 min-w-4 rounded-sm px-1 text-center text-xs tabular-nums', strong ? 'bg-primary text-primary-foreground' : 'bg-muted text-muted-foreground')}>{badge}</span>
        ) : null}
      </button>
    </Tooltip>
  )
  if (!menu) return button
  return (
    <span className="inline-flex shrink-0 items-stretch gap-px">
      {button}
      <Menu
        align="end"
        side={size === 'labelled' ? 'bottom' : 'top'}
        entries={menu.entries}
        trigger={
          <button type="button" data-slot="bar-button" aria-label={menu.label} className={cn(BASE, 'w-5 text-muted-foreground', TONES.neutral)}>
            <Icon icon={ChevronDownIcon} size={14} />
          </button>
        }
      />
    </span>
  )
}

export function countBadge(count: number, from = 1): string | undefined {
  return count >= from ? badgeText(count) : undefined
}
