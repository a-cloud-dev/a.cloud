import { useRef, type ReactNode } from 'react'
import { Link } from '@inertiajs/react'
import { isOutside, OutsideLink } from './OutsideLink'
import { MoreVerticalIcon } from 'lucide-react'
import { IconButton } from './Button'
import { useEvenLeads } from './hooks/useEvenLeads'
import { useIsPhone } from './hooks/useMediaQuery'
import { Menu, type MenuEntry } from './Menu'
import { Icon, type LucideIcon } from './Icon'
import { useListRow } from './listRows'
import { cn } from './shadcn/utils'

type ListProps = { children: ReactNode; label?: string; plain?: boolean; className?: string }

export function List({ children, label, plain = false, className }: ListProps) {
  const listRef = useRef<HTMLUListElement>(null)
  useEvenLeads(listRef)
  return (
    <ul ref={listRef} data-slot="list" aria-label={label} className={cn('m-0 min-w-0 list-none divide-y divide-border p-0', !plain && 'overflow-hidden rounded-md border border-border bg-card', className)}>
      {children}
    </ul>
  )
}

type Content =
  | { children: ReactNode; title?: never; description?: never; icon?: never; leading?: never; meta?: never }
  | { children?: never; title: ReactNode; description?: ReactNode; icon?: LucideIcon; leading?: ReactNode; meta?: ReactNode }

type ItemProps = Content & {
  href?: string
  download?: boolean
  onClick?: () => void
  trailing?: ReactNode
  actions?: ReactNode
  folded?: { label: string; entries: readonly MenuEntry[] }
  check?: ReactNode
  below?: ReactNode
  unread?: boolean
  selected?: boolean
  className?: string
  itemKey?: string
  name?: string
}

const REVEAL = 'transition-opacity focus-within:opacity-100 group-hover/item:opacity-100 has-data-[state=open]:opacity-100 can-hover:opacity-0 group-focus-within/item:opacity-100 data-current:opacity-100'

function Body({ icon, leading, title, description, meta, unread }: Extract<Content, { title: ReactNode }> & { unread?: boolean }) {
  return (
    <>
      {icon ? <Icon icon={icon} size={18} className="shrink-0 text-muted-foreground" /> : null}
      {leading ? <span data-lead className="inline-flex shrink-0">{leading}</span> : null}
      <span className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3">
        <span data-slot="item-text" className={cn('grid min-w-0 grow basis-48', description ? 'gap-0.5 py-2' : undefined)}>
          <span className={cn('truncate text-sm text-foreground max-md:line-clamp-2 max-md:whitespace-normal', (unread || description) && 'font-medium', unread && 'font-bold')}>{title}</span>
          {description ? <span className={cn('truncate text-xs', unread ? 'font-semibold text-foreground' : 'text-muted-foreground')}>{description}</span> : null}
        </span>
        {meta ? <span className="max-w-full truncate text-xs text-muted-foreground tabular-nums">{meta}</span> : null}
      </span>
    </>
  )
}

export function Item(props: ItemProps) {
  const { href, download, onClick, trailing, actions, below, unread, selected, className, itemKey, name = '' } = props
  const inner = props.title === undefined ? props.children : <Body icon={props.icon} leading={props.leading} title={props.title} description={props.description} meta={props.meta} unread={unread} />
  const pressable = href !== undefined || onClick !== undefined
  const phone = useIsPhone()
  const fold = phone ? props.folded : undefined
  const row = useListRow(itemKey, name, pressable)
  const classes = cn('flex min-h-row min-w-0 grow basis-1/2 items-center gap-3 px-3 text-left text-sm text-foreground', pressable && 'cursor-pointer no-underline outline-none focus-visible:ring-2 focus-visible:ring-ring/40 focus-visible:ring-inset', unread && 'font-medium', className)
  const main = onClick ? (
    <button type="button" aria-current={selected ? 'true' : undefined} onClick={onClick} className={classes}>
      {inner}
    </button>
  ) : href !== undefined && download ? (
    <a href={href} download className={classes}>
      {inner}
    </a>
  ) : href !== undefined && isOutside(href) ? (
    <OutsideLink href={href} className={classes}>
      {inner}
    </OutsideLink>
  ) : href !== undefined ? (
    <Link href={href} aria-current={selected ? 'true' : undefined} className={classes}>
      {inner}
    </Link>
  ) : (
    <div className={classes}>{inner}</div>
  )
  return (
    <li data-slot="item" {...row?.props} className={cn('group/item flex min-w-0 flex-wrap items-center outline-none focus-visible:ring-2 focus-visible:ring-ring/40 focus-visible:ring-inset', pressable && 'hover:bg-sidebar', (selected || row?.props['data-checked']) && 'bg-selected hover:bg-selected', row?.className)}>
      {row?.check}
      {props.check ? <span className="flex shrink-0 pl-3">{props.check}</span> : null}
      {main}
      <span className="ml-auto flex max-w-full min-w-0 items-center empty:hidden">
        {trailing ? <span className="flex min-w-0 flex-wrap items-center justify-end gap-1 pr-3">{trailing}</span> : null}
        {actions && !fold ? <span data-slot="row-actions" data-current={selected || undefined} className={cn('flex shrink-0 items-center gap-1 pr-3', REVEAL)}>{actions}</span> : null}
        {row?.menu ? <span data-current={selected || undefined} className={cn('flex shrink-0 items-center pr-2', REVEAL)}>{row.menu(fold?.entries ?? [])}</span> : null}
        {fold && !row?.menu ? (
          <span className="flex shrink-0 items-center pr-2">
            <Menu align="end" trigger={<IconButton small tip={false} icon={MoreVerticalIcon} label={fold.label} />} entries={[...fold.entries]} />
          </span>
        ) : null}
      </span>
      {below ? <div className="w-full border-t border-border">{below}</div> : null}
    </li>
  )
}
