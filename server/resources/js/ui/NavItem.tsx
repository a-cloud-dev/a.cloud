import { router } from '@inertiajs/react'
import { isValidElement, use, type ComponentProps, type DragEvent, type ReactElement, type ReactNode } from 'react'
import { useLocale } from '@/i18n'
import { Icon, type LucideIcon } from './Icon'
import { cn } from './shadcn/utils'
import { listCount } from './NavBadge'
import { NavTarget, type NavAim } from './NavTarget'
import { InStrip } from './navStrip'
import { isOutside } from '@a-cloud/ui/outside'
import { StripItem, useNavName } from './StripItem'
import { nameWhenCut } from './dom/nameWhenCut'

type DropBind = {
  onDragEnter: (event: DragEvent) => void
  onDragOver: (event: DragEvent) => void
  onDragLeave: (event: DragEvent) => void
  onDrop: (event: DragEvent) => void
}

type Props = NavAim & {
  icon: LucideIcon | ReactElement
  label: string
  filledWhenActive?: boolean
  drop?: { isOver: boolean; bind: DropBind }
  prefetch?: boolean
  count?: number | null
  strong?: boolean
  trailing?: ReactNode
  sign?: ReactNode
  indent?: number
}

export const navItemClass =
  'flex h-dense pointer-coarse:h-11 w-full items-center gap-2 rounded-md px-2 text-sm text-muted-foreground no-underline outline-none hover:bg-accent hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/40 aria-[current=page]:bg-accent aria-[current=page]:font-medium aria-[current=page]:text-foreground'

const PRESSED = 'cursor-pointer text-left font-normal aria-pressed:bg-accent aria-pressed:font-medium aria-pressed:text-foreground'

const INDENTS = ['', 'pl-5', 'pl-8', 'pl-11']

type ActionProps = Omit<ComponentProps<'button'>, 'className' | 'type'> & { icon: LucideIcon; label: string; active?: boolean }

export function NavAction({ icon, label, active = false, children, ...rest }: ActionProps) {
  return (
    <button type="button" data-slot="nav-item" aria-pressed={active || undefined} className={cn(navItemClass, PRESSED)} {...rest}>
      <Icon icon={icon} size={16} />
      <span className="flex-1 truncate">{label}</span>
      {children}
    </button>
  )
}

export function NavItem({ href, onPress, pressed, stays, icon, label, active, filledWhenActive = false, drop, prefetch = true, count, strong = false, trailing, sign, indent = 0 }: Props) {
  const name = useNavName(label, count, strong)
  const locale = useLocale()
  if (use(InStrip)) return <StripItem href={href} onPress={onPress} pressed={pressed} stays={stays} icon={icon} label={label} active={active} count={count} strong={strong} trailing={trailing} sign={sign} />
  return (
    <div data-slot="nav-item" className="group/nav relative">
      <NavTarget
        href={href}
        onPress={onPress}
        active={active}
        pressed={pressed}
        stays={stays}
        onPointerEnter={() => (prefetch && href !== undefined && !isOutside(href) ? router.prefetch(href, { method: 'get' }, { cacheFor: '30s' }) : undefined)}
        aria-label={strong ? name : undefined}
        className={cn(navItemClass, href === undefined && PRESSED, INDENTS[Math.min(indent, 3)], drop?.isOver && 'ring-2 ring-primary', sign ? 'pr-16' : trailing ? 'pr-8' : undefined)}
        {...drop?.bind}
      >
        {isValidElement(icon) ? icon : <Icon icon={icon} filled={active && filledWhenActive} size={16} />}
        <span onPointerEnter={(event) => nameWhenCut(event.currentTarget, label)} className={cn('flex-1 truncate', strong && 'font-semibold text-foreground')}>{label}</span>
        {count ? <span className={cn('text-xs tabular-nums', strong ? 'rounded-full bg-primary px-1.5 font-semibold text-primary-foreground' : 'text-subtle')}>{listCount(count, locale)}</span> : null}
        {!count && strong ? <span aria-hidden className="size-2 rounded-full bg-primary" /> : null}
      </NavTarget>
      {sign ? <div className={cn('absolute top-1/2 -translate-y-1/2', trailing ? 'right-8' : 'right-0.5')}>{sign}</div> : null}
      {trailing ? <div className="absolute top-1/2 right-0.5 -translate-y-1/2 md:opacity-0 md:group-hover/nav:opacity-100 md:group-focus-within/nav:opacity-100">{trailing}</div> : null}
    </div>
  )
}
