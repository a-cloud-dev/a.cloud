import { useRef, useState, type DragEvent, type KeyboardEvent, type ReactNode } from 'react'
import { MoreVerticalIcon, PlusIcon } from 'lucide-react'
import { IconButton } from './Button'
import { RowCheck } from './RowCheck'
import { Menu, type MenuEntry } from './Menu'
import { Icon } from './Icon'
import { cn } from './shadcn/utils'
import { draggedOver, endListDrag, listsOf, movingWith, startListDrag } from './hooks/listDrag'
import { moveTo, stepMove, withRange, type ListMove, type Step } from './listMove'
import { ListRowsContext, type ListRows } from './listRows'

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

type MoveMenuProps = { group: string; listKey: string; item: string; title: string; labels: DragListLabels; send: (find: (moving: string[]) => ListMove | null) => void }

function MoveMenu({ group, listKey, item, title, labels, send }: MoveMenuProps) {
  const [others, setOthers] = useState<readonly { key: string; label: string }[]>([])
  const step = (direction: Step) => send((moving) => stepMove(listsOf(group), moving, direction))
  const entries: MenuEntry[] = [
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

function QuickEntry({ label, onAdd }: { label: string; onAdd: (title: string) => void }) {
  const [title, setTitle] = useState('')
  return (
    <form
      className="flex min-h-row items-center gap-3 border-t border-border px-3"
      onSubmit={(event) => {
        event.preventDefault()
        event.stopPropagation()
        if (title.trim() === '') return
        onAdd(title.trim())
        setTitle('')
      }}
    >
      <Icon icon={PlusIcon} size={16} className="shrink-0 text-muted-foreground" />
      <input aria-label={label} placeholder={label} value={title} enterKeyHint="enter" onChange={(event) => setTitle(event.target.value)} className="h-dense min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-muted-foreground" />
    </form>
  )
}

export function DragList({ group, listKey, label, labels, items, selection, onMove, onAdd, children }: Props) {
  const [over, setOver] = useState<{ before: string | null } | null>(null)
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
  const drop = (event: DragEvent<HTMLElement>) => {
    const moving = draggedOver(group)
    if (!onMove || moving === null || over === null) return
    event.preventDefault()
    event.stopPropagation()
    setOver(null)
    endListDrag()
    const move = moveTo(listsOf(group), moving, listKey, over.before)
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
    return {
      props: {
        'data-item': item,
        'data-checked': checked || undefined,
        draggable: onMove !== undefined,
        tabIndex: onMove && !pressable ? 0 : undefined,
        onDragStart: (event) => {
          event.dataTransfer.effectAllowed = 'move'
          event.dataTransfer.setData('text/plain', title)
          startListDrag(group, item)
        },
        onDragEnd: () => {
          endListDrag()
          setOver(null)
        },
        onDragOver: (event) => hover(event, after(event) ? next : item),
        onDrop: drop,
        onKeyDown: (event) => press(event, item),
      },
      className: cn(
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
      menu: onMove ? <MoveMenu group={group} listKey={listKey} item={item} title={title} labels={labels} send={(find) => send(find, item)} /> : null,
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
      onDrop={drop}
      className={cn('min-w-0 overflow-hidden rounded-md border border-border bg-card', over !== null && items.length === 0 && 'ring-2 ring-primary')}
    >
      <ListRowsContext value={rows}>{children}</ListRowsContext>
      {onAdd ? <QuickEntry label={labels.add} onAdd={onAdd} /> : null}
    </div>
  )
}
