import { useRef, type KeyboardEvent, type ReactNode } from 'react'
import { Link } from '@inertiajs/react'
import { useT } from '@/i18n'
import { isOutside } from '@a-cloud/ui/outside'
import { OutsideLink } from './OutsideLink'
import { MoreVerticalIcon } from 'lucide-react'
import { IconButton } from './Button'
import { useEvenLeads } from './useEvenLeads'
import { useIsPhone } from './hooks/useMediaQuery'
import { Menu, type MenuEntry } from './Menu'
import { Icon, type LucideIcon } from './Icon'
import { useListRow } from './listRows'
import { HELD_BY_FINGER } from './drag'
import { useHold } from './useHold'
import { useRowKeys } from './useRowKeys'
import { useRowTitle } from './RowTitleField'
import { cn } from './shadcn/utils'

type ListProps = { children: ReactNode; label?: string; plain?: boolean; className?: string }

export function List({ children, label, plain = false, className }: ListProps) {
  const listRef = useRef<HTMLUListElement>(null)
  useEvenLeads(listRef)
  useRowKeys(listRef)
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
  onHold?: () => void
  roomy?: boolean
  trailing?: ReactNode
  actions?: ReactNode
  folded?: { label: string; entries: readonly MenuEntry[]; always?: boolean }
  check?: ReactNode
  below?: ReactNode
  expanded?: boolean
  ends?: ReactNode
  endsWide?: boolean
  oneLine?: boolean
  wrap?: boolean
  unread?: boolean
  selected?: boolean
  className?: string
  indent?: boolean
  onIndent?: (into: boolean) => void
  onRename?: (title: string) => void
  more?: (rename: (() => void) | undefined) => readonly MenuEntry[]
  place?: string
  itemKey?: string
  name?: string
}

const REVEAL = 'can-hover:absolute can-hover:right-0 can-hover:opacity-0 focus-within:static focus-within:opacity-100 group-hover/item:static group-hover/item:opacity-100 has-data-[state=open]:static has-data-[state=open]:opacity-100 group-focus-within/item:static group-focus-within/item:opacity-100 data-current:static data-current:opacity-100'

const ONE_LINE = 'truncate'
const PHONE_LINES = 'truncate max-md:line-clamp-2 max-md:whitespace-normal'
const DESCRIPTION = 'truncate max-md:line-clamp-3 max-md:whitespace-normal'
const BESIDE_IF_IT_FITS = 'max-md:basis-60'
const ENDS = 'flex max-w-2/3 shrink-0 items-center overflow-x-clip pr-3 whitespace-nowrap'
const BESIDE = 'flex min-w-0 grow basis-0 items-center'
const BELOW = '@max-lg/row:flex-col @max-lg/row:items-stretch @max-lg/row:pb-2'
const ABOVE_QUESTION = 'basis-1/2'
const WIDE_ONLY = '@max-lg/row:hidden'
const SECOND_LINE = '@max-lg/row:h-6 @max-lg/row:max-w-full @max-lg/row:pr-0'
const AS_HIGH_AS_OTHERS = '@max-lg/row:[[data-slot=list]:has([data-slot=item-ends])_&]:min-h-16'

function Body({ icon, leading, title, description, meta, unread, single, wrap, field }: Extract<Content, { title: ReactNode }> & { field?: ReactNode; unread?: boolean; single?: boolean; wrap?: boolean }) {
  return (
    <>
      {icon ? <Icon icon={icon} size={18} className="shrink-0 text-muted-foreground" /> : null}
      {leading ? <span data-lead className="inline-flex shrink-0">{leading}</span> : null}
      <span className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3">
        <span data-slot="item-text" className={cn('grid min-w-0 grow basis-48', description ? 'gap-0.5 py-2' : !single && 'max-md:py-1.5')}>
          {field ?? <span data-slot="item-title" className={cn('text-sm text-foreground', wrap ? 'line-clamp-2 wrap-anywhere whitespace-normal' : single ? ONE_LINE : PHONE_LINES, (unread || description) && 'font-medium', unread && 'font-bold')}>{title}</span>}
          {description ? <span className={cn('text-xs', single ? 'truncate' : DESCRIPTION, unread ? 'font-semibold text-foreground' : 'text-muted-foreground')}>{description}</span> : null}
        </span>
        {meta ? <span className="max-w-full truncate text-xs text-muted-foreground tabular-nums">{meta}</span> : null}
      </span>
    </>
  )
}

const PRESSED = 'cursor-pointer no-underline outline-none focus-visible:ring-2 focus-visible:ring-ring/40 focus-visible:ring-inset'
const INDENTS: Partial<Record<string, boolean>> = { ArrowRight: true, ArrowLeft: false }

const isPlain = ({ altKey, ctrlKey, metaKey, target }: KeyboardEvent) => !altKey && !ctrlKey && !metaKey && !(target instanceof HTMLInputElement)

type MainProps = Pick<ItemProps, 'href' | 'download' | 'onClick' | 'expanded' | 'selected'> & { children: ReactNode; className: string; keys?: string }

function Main({ href, download, onClick, expanded, selected, children, className, keys }: MainProps) {
  const stop = { 'data-row-stop': true, 'aria-keyshortcuts': keys, className }
  const current = selected ? 'true' : undefined
  if (onClick) return <button type="button" {...stop} aria-expanded={expanded} aria-current={current} onClick={onClick}>{children}</button>
  if (href === undefined) return <div className={className}>{children}</div>
  if (download) return <a href={href} {...stop} download>{children}</a>
  if (isOutside(href)) return <OutsideLink href={href} {...stop}>{children}</OutsideLink>
  return <Link href={href} {...stop} aria-expanded={expanded} aria-current={current}>{children}</Link>
}

function RowMenus({ props, menu, more }: { props: ItemProps; menu?: (before: readonly MenuEntry[]) => ReactNode; more: readonly MenuEntry[] }) {
  const phone = useIsPhone()
  const { actions, folded, selected, trailing, name = '' } = props
  const t = useT()
  const fold = phone || folded?.always ? folded : undefined
  const entries = [...(fold?.entries ?? []), ...more]
  const button = menu ? menu(entries) : entries.length > 0 ? <Menu align="end" trigger={<IconButton small tip={false} icon={MoreVerticalIcon} label={folded?.label ?? t('plugin.row.actions', { title: name })} />} entries={entries} /> : null
  const buttons = fold ? undefined : actions
  const stands = fold !== undefined && !menu
  return (
    <span className="ml-auto flex min-h-row max-w-full min-w-0 items-center empty:hidden">
      {trailing ? <span className="flex min-w-0 flex-wrap items-center justify-end gap-1 pr-3 max-md:py-2">{trailing}</span> : null}
      {buttons || button ? (
        <span data-slot={stands ? undefined : 'row-actions'} data-current={selected || undefined} className={cn('flex shrink-0 items-center gap-1', button ? 'pr-2' : 'pr-3', !stands && REVEAL)}>
          {buttons}
          {button}
        </span>
      ) : null}
    </span>
  )
}

export function Item(props: ItemProps) {
  const { onHold, roomy = false, trailing, below, ends, endsWide = false, oneLine = false, unread, selected, className, itemKey, name = '', indent = false, onIndent } = props
  const rowRef = useRef<HTMLLIElement>(null)
  const typing = useRowTitle(rowRef, name, props.onRename)
  const stacks = Boolean(ends) && !oneLine && !endsWide
  const single = oneLine || Boolean(ends)
  const inner = props.title === undefined ? props.children : <Body icon={props.icon} leading={props.leading} title={props.title} description={props.description} meta={props.meta} unread={unread} single={single} wrap={props.wrap && !oneLine} field={typing.field} />
  const opens = props.href !== undefined || props.onClick !== undefined
  const onClick = props.onClick ?? (props.href === undefined ? typing.start : undefined)
  const pressable = opens || onClick !== undefined
  const row = useListRow(itemKey, name, pressable)
  const hold = useHold(row?.props.draggable ? undefined : onHold)
  const classes = cn('flex min-h-row pointer-coarse:min-h-11 min-w-0 grow basis-1/2 items-center gap-3 px-3 text-left text-sm text-foreground', single && 'min-w-0', trailing && BESIDE_IF_IT_FITS, roomy && 'min-h-13', stacks && '@max-lg/row:min-h-8', !stacks && !oneLine && (ends === null || endsWide) && AS_HIGH_AS_OTHERS, pressable && PRESSED, !opens && 'cursor-text', unread && 'font-medium', className)
  const keys = cn(typing.start && 'F2', onIndent && 'Shift+ArrowRight Shift+ArrowLeft') || undefined
  const main = typing.field ? <div className={classes}>{inner}</div> : <Main href={props.href} download={props.download} onClick={onClick} expanded={props.expanded} selected={selected} className={classes} keys={keys}>{inner}</Main>
  const press = (event: KeyboardEvent<HTMLElement>) => {
    row?.props.onKeyDown?.(event)
    if (event.defaultPrevented || !isPlain(event)) return
    const into = event.shiftKey ? INDENTS[event.key] : undefined
    if (event.key === 'F2' && typing.start) typing.start()
    else if (into !== undefined && onIndent) onIndent(into)
    else return
    event.preventDefault()
  }
  const stands = onIndent && !pressable ? { 'data-item': itemKey ?? '', tabIndex: 0 } : undefined
  return (
    <li ref={rowRef} data-slot="item" data-place={props.place} aria-level={indent ? 2 : undefined} {...row?.props} {...hold} {...stands} draggable={typing.field ? false : row?.props.draggable} onKeyDown={press} className={cn(hold && HELD_BY_FINGER, 'group/item relative flex min-w-0 flex-wrap items-center outline-none', indent && 'pl-7', (ends !== undefined || oneLine) && '@container/row', 'focus-visible:ring-2 focus-visible:ring-ring/40 focus-visible:ring-inset', opens && 'hover:bg-sidebar', (selected || row?.props['data-checked']) && 'bg-selected hover:bg-selected', row?.className)}>
      {row?.check}
      {props.check ? <span className="flex shrink-0 pl-3">{props.check}</span> : null}
      {ends ? (
        <span className={cn(BESIDE, below && ABOVE_QUESTION, stacks && BELOW)}>
          <span className={cn('flex grow items-stretch', oneLine ? 'min-w-24' : 'min-w-40', stacks && '@max-lg/row:min-w-0')}>{main}</span>
          <span data-slot={endsWide ? 'item-ends-wide' : 'item-ends'} className={cn(ENDS, endsWide && WIDE_ONLY, stacks && SECOND_LINE, stacks && props.wrap && '@max-lg/row:h-auto', stacks && (props.leading ? '@max-lg/row:pl-[calc(var(--lead,1rem)+1.5rem)]' : '@max-lg/row:pl-3'))}>{ends}</span>
        </span>
      ) : main}
      <RowMenus props={props} menu={row?.menu} more={props.more?.(opens ? typing.start : undefined) ?? []} />
      {below ? <div data-slot="item-below" className="w-full border-t border-border">{below}</div> : null}
    </li>
  )
}
