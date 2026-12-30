import { useRef, useState, type KeyboardEvent, type MouseEvent, type PointerEvent, type ReactElement, type ReactNode } from 'react'
import { Link } from '@inertiajs/react'
import { isOutside } from '@a-cloud/ui/outside'
import { ContextMenu as ContextPrimitive, DropdownMenu as DropdownPrimitive } from 'radix-ui'
import { keepMovedFocus, returnFocusInto } from './dom/returnFocus'
import { useFrameEntered } from './hooks/useFrameEntered'
import { useIsPhone } from './hooks/useMediaQuery'
import { glyph, type LucideIcon } from './Icon'
import { surfaceClass } from './shadcn/popover'
import { cn } from './shadcn/utils'
import { OutsideLink } from './OutsideLink'
import { ArrowLeftIcon, CheckIcon, ChevronRightIcon } from 'lucide-react'

export type MenuItemEntry = {
  kind?: 'item'
  id: string
  label: ReactNode
  text?: string
  icon?: LucideIcon | ReactElement
  shortcut?: string
  description?: string
  danger?: boolean
  disabled?: boolean
  checked?: boolean
  selected?: boolean
  submenu?: MenuEntry[]
  href?: string
  onHighlight?: (on: boolean) => void
  onSelect?: () => void
}

export type MenuEntry = MenuItemEntry | { kind: 'separator'; id: string } | { kind: 'heading'; id: string; label: string } | { kind: 'node'; id: string; node: ReactNode }

type Parts = typeof DropdownPrimitive | typeof ContextPrimitive

const contentClass = cn(surfaceClass, 'max-h-(--radix-popper-available-height) max-w-(--radix-popper-available-width) min-w-44 overflow-y-auto p-1')

const itemClass =
  'relative flex min-h-control pointer-coarse:min-h-11 cursor-default items-center gap-2 rounded-sm px-2 text-sm text-popover-foreground outline-none select-none focus:bg-accent data-[disabled]:pointer-events-none data-[disabled]:opacity-40 data-[state=open]:bg-accent data-[danger]:text-destructive'

function hasLeading(entries: readonly MenuEntry[]): boolean {
  return entries.some((entry) => (entry.kind === undefined || entry.kind === 'item') && (entry.icon !== undefined || entry.checked !== undefined))
}

function Leading({ entry, reserve }: { entry: MenuItemEntry; reserve: boolean }) {
  if (entry.icon) return <span className={cn('inline-flex shrink-0', entry.danger ? 'text-destructive' : 'text-muted-foreground')}>{glyph(entry.icon, 16)}</span>
  if (entry.checked !== undefined) return <CheckIcon className={cn('size-4 shrink-0', entry.checked ? 'visible' : 'invisible')} />
  return reserve ? <span className="size-4 shrink-0" /> : null
}

function Body({ entry }: { entry: MenuItemEntry }) {
  return (
    <>
      <span className={cn('flex min-w-0 flex-1 flex-col', entry.description && 'py-1.5')}>
        <span className="truncate">{entry.label}</span>
        {entry.description ? <span className="text-xs text-muted-foreground">{entry.description}</span> : null}
      </span>
      {(entry.icon && entry.checked) || (entry.checked === undefined && entry.selected) ? <CheckIcon className="size-4 shrink-0 text-foreground" /> : null}
      {entry.shortcut ? <kbd className="ml-4 font-sans text-xs text-muted-foreground">{entry.shortcut}</kbd> : null}
    </>
  )
}

const linked = (href: string, inner: ReactElement) => (isOutside(href) ? <OutsideLink href={href}>{inner}</OutsideLink> : <Link href={href}>{inner}</Link>)

type Inside = { enter: (id: string) => void; left: string | null }

const takeFocus = (node: HTMLElement | null) => node?.focus()

const onKey = (key: string, act: () => void) => (event: KeyboardEvent) => {
  if (event.key !== key) return
  event.preventDefault()
  act()
}

const stayOpen = (act: () => void) => (event: Event) => {
  event.preventDefault()
  act()
}

function PhoneEntries({ parts: P, entries }: { parts: Parts; entries: readonly MenuEntry[] }) {
  const [path, setPath] = useState<readonly string[]>([])
  const [left, setLeft] = useState<string | null>(null)
  const { shown, parent } = path.reduce<{ shown: readonly MenuEntry[]; parent?: MenuItemEntry }>(
    (at, id) => {
      const found = at.shown.find((entry): entry is MenuItemEntry => entry.id === id && (entry.kind === undefined || entry.kind === 'item'))
      return found?.submenu ? { shown: found.submenu, parent: found } : at
    },
    { shown: entries },
  )
  const enter = (id: string) => {
    setLeft(null)
    setPath([...path, id])
  }
  const leave = () => {
    setLeft(path.at(-1) ?? null)
    setPath(path.slice(0, -1))
  }
  if (!parent) return <Entries parts={P} entries={shown} inside={{ enter, left }} />
  return (
    <div key={path.join('/')} onKeyDown={onKey('ArrowLeft', leave)}>
      <P.Item ref={left === null ? takeFocus : undefined} className={cn(itemClass, 'font-medium')} aria-expanded onSelect={stayOpen(leave)}>
        <ArrowLeftIcon className="size-4 shrink-0 text-muted-foreground" />
        <span className="truncate">{parent.label}</span>
      </P.Item>
      <P.Separator className="-mx-1 my-1 h-px bg-border" />
      <Entries parts={P} entries={shown} inside={{ enter, left }} />
    </div>
  )
}

function AllEntries(props: { parts: Parts; entries: readonly MenuEntry[] }) {
  return useIsPhone() ? <PhoneEntries {...props} /> : <Entries {...props} />
}

function Entries({ parts: P, entries, inside }: { parts: Parts; entries: readonly MenuEntry[]; inside?: Inside }) {
  const reserve = hasLeading(entries)
  return entries.map((entry) => {
    switch (entry.kind) {
      case 'separator':
        return <P.Separator key={entry.id} className="-mx-1 my-1 h-px bg-border" />
      case 'heading':
        return (
          <P.Label key={entry.id} className="px-2 pt-1.5 pb-1 text-xs font-medium text-muted-foreground">
            {entry.label}
          </P.Label>
        )
      case 'node':
        return (
          <div key={entry.id} className="px-2 py-1" onKeyDown={(event) => event.stopPropagation()}>
            {entry.node}
          </div>
        )
      case 'item':
      case undefined: {
        const href = entry.disabled ? undefined : entry.href
        const inner = (
          <>
            <Leading entry={entry} reserve={reserve} />
            <Body entry={entry} />
          </>
        )
        const highlight = {
          onFocus: () => entry.onHighlight?.(true),
          onBlur: () => entry.onHighlight?.(false),
        }
        if (entry.submenu && inside) {
          const open = () => inside.enter(entry.id)
          return (
            <P.Item
              key={entry.id}
              ref={inside.left === entry.id ? takeFocus : undefined}
              className={itemClass}
              disabled={entry.disabled}
              data-danger={entry.danger || undefined}
              aria-haspopup="menu"
              aria-expanded={false}
              onSelect={stayOpen(open)}
              onKeyDown={onKey('ArrowRight', open)}
              {...highlight}
            >
              <Leading entry={entry} reserve={reserve} />
              <Body entry={entry} />
              <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
            </P.Item>
          )
        }
        if (entry.submenu) {
          return (
            <P.Sub key={entry.id}>
              <P.SubTrigger className={itemClass} disabled={entry.disabled} data-danger={entry.danger || undefined} {...highlight}>
                <Leading entry={entry} reserve={reserve} />
                <Body entry={entry} />
                <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
              </P.SubTrigger>
              <P.Portal>
                <P.SubContent className={contentClass} sideOffset={4} alignOffset={-4}>
                  <Entries parts={P} entries={entry.submenu} />
                </P.SubContent>
              </P.Portal>
            </P.Sub>
          )
        }
        return (
          <P.Item
            key={entry.id}
            asChild={href !== undefined}
            className={cn(itemClass, 'no-underline', entry.selected && entry.checked === undefined && 'font-medium')}
            disabled={entry.disabled}
            role={entry.checked === undefined ? 'menuitem' : 'menuitemcheckbox'}
            aria-checked={entry.checked}
            data-danger={entry.danger || undefined}
            onSelect={() => {
              entry.onHighlight?.(false)
              entry.onSelect?.()
            }}
            {...highlight}
          >
            {href === undefined ? inner : linked(href, inner)}
          </P.Item>
        )
      }
    }
  })
}

type MenuProps = {
  trigger: ReactElement<{ onClick?: (event: MouseEvent<HTMLElement>) => void }>
  entries: readonly MenuEntry[]
  align?: 'start' | 'center' | 'end'
  side?: 'top' | 'bottom' | 'left' | 'right'
  open?: boolean
  onOpenChange?: (open: boolean) => void
  restoreFocus?: boolean
  label?: string
  keepBelow?: number
  pullChooses?: boolean
}

const refuse = (event: PointerEvent) => event.preventDefault()

export function Menu({ trigger, entries, align = 'start', side = 'bottom', open, onOpenChange, restoreFocus = true, label, keepBelow = 0, pullChooses = true }: MenuProps) {
  const [ownOpen, setOwnOpen] = useState(false)
  const [opening, setOpening] = useState(0)
  const triggerRef = useRef<HTMLButtonElement>(null)
  const leftOutside = useRef(false)
  const change = (next: boolean) => {
    if (next) {
      leftOutside.current = false
      setOpening((count) => count + 1)
    }
    setOwnOpen(next)
    onOpenChange?.(next)
  }
  const leaveForFrame = () => {
    leftOutside.current = true
    change(false)
  }
  useFrameEntered(leaveForFrame, open ?? ownOpen)
  return (
    <DropdownPrimitive.Root open={open ?? ownOpen} onOpenChange={change} modal={false}>
      <DropdownPrimitive.Trigger asChild ref={triggerRef} data-slot="menu-trigger">
        {trigger}
      </DropdownPrimitive.Trigger>
      <DropdownPrimitive.Portal>
        <DropdownPrimitive.Content
          key={opening}
          data-slot="menu"
          {...(label === undefined ? {} : { 'aria-label': label, 'aria-labelledby': undefined })}
          className={contentClass}
          align={align}
          side={side}
          sideOffset={4}
          collisionPadding={{ top: keepBelow }}
          onPointerUpCapture={pullChooses ? undefined : refuse}
          onFocusOutside={(event) => event.preventDefault()}
          onInteractOutside={(event) => {
            if (event.defaultPrevented) return
            if (event.target instanceof Node && triggerRef.current?.contains(event.target)) event.preventDefault()
            else leftOutside.current = true
          }}
          onCloseAutoFocus={(event) => {
            event.preventDefault()
            if (restoreFocus && !leftOutside.current) returnFocusInto(triggerRef.current)
          }}
        >
          <AllEntries parts={DropdownPrimitive} entries={entries} />
        </DropdownPrimitive.Content>
      </DropdownPrimitive.Portal>
    </DropdownPrimitive.Root>
  )
}

type ContextProps = {
  children: ReactElement<{ onContextMenu?: (event: MouseEvent<HTMLElement>) => void }>
  entries: readonly MenuEntry[]
  onOpen?: () => void
  disabled?: boolean
}

export function ContextMenu({ children, entries, onOpen, disabled }: ContextProps) {
  return (
    <ContextPrimitive.Root modal={false} onOpenChange={(next) => (next ? onOpen?.() : undefined)}>
      <ContextPrimitive.Trigger asChild disabled={disabled}>
        {children}
      </ContextPrimitive.Trigger>
      <ContextPrimitive.Portal>
        <ContextPrimitive.Content data-slot="menu" className={contentClass} onCloseAutoFocus={keepMovedFocus}>
          <AllEntries parts={ContextPrimitive} entries={entries} />
        </ContextPrimitive.Content>
      </ContextPrimitive.Portal>
    </ContextPrimitive.Root>
  )
}
