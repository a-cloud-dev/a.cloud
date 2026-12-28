import { useRef, useState, type DragEvent, type KeyboardEvent, type ReactNode } from 'react'
import { useT } from '@/i18n'
import { MoreVerticalIcon } from 'lucide-react'
import { IconButton } from './Button'
import { RowCheck } from './RowCheck'
import { Menu, type MenuEntry } from './Menu'
import { cn } from './shadcn/utils'
import { HELD_BY_FINGER, useFingerDrag } from './drag'
import { draggedOver, endListDrag, lifted, listsOf, movingWith, startListDrag } from './listDrag'
import { moveTo, stepMove, withRange, type ListMove, type Step } from './listMove'
import { ListRowsContext, type ListRows } from './listRows'
import { QuickEntry } from './QuickEntry'
import { useStore } from '@/store'

type Props = {
  group: string
  listKey: string
  label: string
  add?: string
  items: readonly string[]
  selection?: { selected: readonly string[]; onChange: (items: string[]) => void }
  onMove?: (move: ListMove) => void
  onAdd?: (title: string) => void
  children: ReactNode
}

const STEPS: Partial<Record<string, Step>> = { ArrowUp: 'up', ArrowDown: 'down' }

function after(event: DragEvent<HTMLElement>): boolean {
  const box = event.currentTarget.getBoundingClientRect()
  return event.clientY > box.top + box.height / 2
}

type MoveMenuProps = { group: string; listKey: string; item: string; title: string; before: readonly MenuEntry[]; send: (find: (moving: string[]) => ListMove | null) => void }

function MoveMenu({ group, listKey, item, title, before, send }: MoveMenuProps) {
  const t = useT()
  const [others, setOthers] = useState<readonly { key: string; label: string }[]>([])
  const step = (direction: Step) => send((moving) => stepMove(listsOf(group), moving, direction))
  const entries: MenuEntry[] = [
    ...before,
    ...(before.length > 0 ? [{ kind: 'separator' as const, id: 'moves' }] : []),
    { id: 'up', label: t('plugin.list.up'), onSelect: () => step('up') },
    { id: 'down', label: t('plugin.list.down'), onSelect: () => step('down') },
    ...others.map((other) => ({ id: `to:${other.key}`, label: t('plugin.list.moveTo', { list: other.label }), onSelect: () => send((moving) => moveTo(listsOf(group), moving, other.key, null)) })),
  ]
  return (
    <Menu
      trigger={<IconButton small tip={false} icon={MoreVerticalIcon} label={t('plugin.list.more', { title })} data-item-menu={item} />}
      entries={entries}
      onOpenChange={(open) => {
        if (open) setOthers(listsOf(group).filter((list) => list.key !== listKey))
      }}
    />
  )
}

export function DragList({ group, listKey, label, add, items, selection, onMove, onAdd, children }: Props) {
  const t = useT()
  const [over, setOver] = useState<{ before: string | null } | null>(null)
  const carried = useStore(lifted)
  const holder = useRef<HTMLDivElement>(null)
  useFingerDrag(holder)
  const anchor = useRef<string | null>(null)
  const ranged = useRef(false)
  const send = (find: (moving: string[]) => ListMove | null, item: string) => {
    const move = find(movingWith(group, item))
    if (move) onMove?.(move)
  }
  const hover = (event: DragEvent<HTMLElement>, before: string | null) => {
    if (!onMove || draggedOver(group) === null) return
    event.preventDefault()
    event.stopPropagation()
    setOver({ before })
  }
  const drop = (event: DragEvent<HTMLElement>, before: string | null) => {
    const moving = draggedOver(group)
    if (!onMove || moving === null) return
    event.preventDefault()
    event.stopPropagation()
    setOver(null)
    endListDrag()
    const move = moveTo(listsOf(group), moving, listKey, before)
    if (move) onMove(move)
  }
  const press = (event: KeyboardEvent<HTMLElement>, item: string) => {
    const step = STEPS[event.key]
    if (event.target instanceof HTMLInputElement || !(event.target instanceof Node && event.currentTarget.contains(event.target))) return
    if (!step || !event.shiftKey || event.altKey || event.ctrlKey || event.metaKey || !onMove) return
    event.preventDefault()
    send((moving) => stepMove(listsOf(group), moving, step), item)
  }
  const rows: ListRows = (item, title, pressable) => {
    const checked = selection?.selected.includes(item) ?? false
    const next = items[items.indexOf(item) + 1] ?? null
    const spot = (event: DragEvent<HTMLElement>) => (after(event) ? next : item)
    return {
      props: {
        'data-item': item,
        'data-checked': checked || undefined,
        draggable: onMove !== undefined,
        tabIndex: onMove && !pressable ? 0 : undefined,
        onDragStart: (event) => {
          startListDrag(event, group, item, title)
        },
        onDragEnd: () => {
          endListDrag()
          setOver(null)
        },
        onDragEnter: (event) => hover(event, spot(event)),
        onDragOver: (event) => hover(event, spot(event)),
        onDrop: (event) => drop(event, spot(event)),
        onKeyDown: (event) => press(event, item),
      },
      className: cn(
        onMove && HELD_BY_FINGER,
        carried?.group === group && carried.items.includes(item) && 'opacity-40',
        over?.before === item && 'shadow-[inset_0_2px_0_var(--color-primary)]',
        over !== null && over.before === null && next === null && 'shadow-[inset_0_-2px_0_var(--color-primary)]',
      ),
      check: selection ? (
        <span
          className="flex shrink-0 self-stretch pl-3"
          onClickCapture={(event) => {
            ranged.current = event.shiftKey
          }}
        >
          <RowCheck
            className="self-center"
            label={t('plugin.table.select', { name: title })}
            checked={checked}
            onChange={(on) => {
              selection.onChange(withRange(items, selection.selected, ranged.current ? anchor.current : null, item, on))
              anchor.current = item
            }}
          />
        </span>
      ) : null,
      menu: onMove ? (before) => <MoveMenu group={group} listKey={listKey} item={item} title={title} before={before} send={(find) => send(find, item)} /> : undefined,
    }
  }
  return (
    <div
      ref={holder}
      data-list-group={group}
      data-list={listKey}
      data-label={label}
      onDragOver={(event) => hover(event, null)}
      onDragLeave={(event) => {
        if (!(event.relatedTarget instanceof Node) || !event.currentTarget.contains(event.relatedTarget)) setOver(null)
      }}
      onDrop={(event) => drop(event, null)}
      className={cn('min-w-0 overflow-hidden rounded-md border border-border bg-card', over !== null && items.length === 0 && 'ring-2 ring-primary')}
    >
      <ListRowsContext value={rows}>{children}</ListRowsContext>
      {onAdd ? <QuickEntry label={add ?? t('plugin.list.add')} onAdd={onAdd} className="border-t border-border px-3" /> : null}
    </div>
  )
}
