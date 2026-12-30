import { isValidElement, type ReactElement, type ReactNode } from 'react'
import { useT } from '@/i18n'
import { Icon, type LucideIcon } from './Icon'
import { documentLanguage } from './dom/documentLanguage'
import { Menu, type MenuEntry } from './Menu'
import { NavBadge } from './NavBadge'
import { NavTarget, type NavAim } from './NavTarget'
import { cn } from './shadcn/utils'

type StripItemProps = NavAim & {
  icon: LucideIcon | ReactElement
  label: string
  count?: number | null
  strong?: boolean
  className?: string
  trailing?: ReactNode
  sign?: ReactNode
}

export const IN_REACH = 'md:opacity-0 md:group-hover/nav:opacity-100 md:group-focus-within/nav:opacity-100'

const stripClass =
  'group/strip flex w-full min-w-0 cursor-pointer flex-col items-center gap-0.5 rounded-md px-0.5 py-1.5 text-center text-[10px] leading-3 text-muted-foreground no-underline outline-none hover:bg-accent hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/40 aria-[current=page]:bg-accent aria-[current=page]:font-medium aria-[current=page]:text-foreground aria-pressed:bg-accent aria-pressed:font-medium aria-pressed:text-foreground'

function StripFace({ icon, label, count, strong, children }: Pick<StripItemProps, 'icon' | 'label' | 'count' | 'strong'> & { children?: ReactNode }) {
  return (
    <>
      <span className="relative inline-flex size-5 items-center justify-center">
        {isValidElement(icon) ? icon : <Icon icon={icon} size={20} />}
        <NavBadge count={count} strong={strong} />
      </span>
      <span data-slot="nav-label" lang={documentLanguage()} className="line-clamp-2 w-full break-words hyphens-auto">
        {label}
      </span>
      {children}
    </>
  )
}

export function useNavName(label: string, count?: number | null, strong?: boolean): string {
  const t = useT()
  if (count) return `${label}, ${count}`
  return strong ? t('shell.nav.unread', { label }) : label
}

export function StripItem({ href, onPress, pressed, stays, icon, label, active, count, strong, className, trailing, sign }: StripItemProps) {
  const name = useNavName(label, count, strong)
  const item = (
    <NavTarget href={href} onPress={onPress} active={active} pressed={pressed} stays={stays} aria-label={name} title={label} data-slot="nav-item" className={cn(stripClass, className)}>
      <StripFace icon={icon} label={label} count={count} strong={strong} />
    </NavTarget>
  )
  if (!trailing && !sign) return item
  return (
    <div className="group/nav relative w-full">
      {item}
      {sign ? <div className="absolute top-0 left-0">{sign}</div> : null}
      {trailing ? <div className={cn('absolute top-0 right-0', IN_REACH)}>{trailing}</div> : null}
    </div>
  )
}

type MoreProps = { icon: LucideIcon; entries: readonly MenuEntry[]; active: boolean; strong: boolean; className?: string }

export function StripMore({ icon, entries, active, strong, className }: MoreProps) {
  const t = useT()
  const more = t('shell.nav.more')
  const trigger = (
    <button type="button" aria-label={more} aria-current={active ? 'page' : undefined} className={cn(stripClass, className)}>
      <StripFace icon={icon} label={more} strong={strong} />
    </button>
  )
  return <Menu align="end" trigger={trigger} entries={entries} />
}
