import { useRef, useState, useSyncExternalStore, type DragEvent, type KeyboardEvent, type ReactNode } from 'react'
import { MoreVerticalIcon } from 'lucide-react'
import { IconButton } from './Button'
import { RowCheck } from './RowCheck'
import { Menu, type MenuEntry } from './Menu'
import { cn } from './shadcn/utils'
import { draggedOver, endListDrag, liftedOf, listsOf, movingWith, startListDrag, watchLifted } from './hooks/listDrag'
import { moveTo, stepMove, withRange, type ListMove, type Step } from './listMove'
import { ListRowsContext, type ListRows } from './listRows'
import { QuickEntry } from './QuickEntry'

export type DragListLabels = { select: (title: string) => string; more: (title: string) => string; up: string; down: string; moveTo: (list: string) => string; add: string }

type Props = {
  group: string
  listKey: string
  label: string
  labels: DragListLabels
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

type MoveMenuProps = { group: string; listKey: string; item: string; title: string; labels: DragListLabels; before: readonly MenuEntry[]; send: (find: (moving: string[]) => ListMove | null) => void }

function MoveMenu({ group, listKey, item, title, labels, before, send }: MoveMenuProps) {
  const [others, setOthers] = useState<readonly { key: string; label: string }[]>([])
  const step = (direction: Step) => send((moving) => stepMove(listsOf(group), moving, direction))
  const entries: MenuEntry[] = [
    ...before,
    ...(before.length > 0 ? [{ kind: 'separator' as const, id: 'moves' }] : []),
    { id: 'up', label: labels.up, onSelect: () => step('up') },
    { id: 'down', label: labels.down, onSelect: () => step('down') },
    ...others.map((other) => ({ id: `to:${other.key}`, label: labels.moveTo(other.label), onSelect: () => send((moving) => moveTo(listsOf(group), moving, other.key, null)) })),
  ]
  return (
    <Menu
      trigger={<IconButton small tip={false} icon={MoreVerticalIcon} label={labels.more(title)} data-item-menu={item} />}
      entries={entries}
      onOpenChange={(open) => {
        if (open) setOthers(listsOf(group).filter((list) => list.key !== listKey))
      }}
    />
  )
}

export function DragList({ group, listKey, label, labels, items, selection, onMove, onAdd, children }: Props) {
  const [over, setOver] = useState<{ before: string | null } | null>(null)
  const lifted = useSyncExternalStore(watchLifted, liftedOf)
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
        lifted?.group === group && lifted.items.includes(item) && 'opacity-40',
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
            label={labels.select(title)}
            checked={checked}
            onChange={(on) => {
              selection.onChange(withRange(items, selection.selected, ranged.current ? anchor.current : null, item, on))
              anchor.current = item
            }}
          />
        </span>
      ) : null,
      menu: onMove ? (before) => <MoveMenu group={group} listKey={listKey} item={item} title={title} labels={labels} before={before} send={(find) => send(find, item)} /> : undefined,
    }
  }
  return (
    <div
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
      {onAdd ? <QuickEntry label={labels.add} onAdd={onAdd} className="border-t border-border px-3" /> : null}
    </div>
  )
}
