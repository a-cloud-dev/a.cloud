import { useRef, useState, type KeyboardEvent, type ReactNode } from 'react'
import { ChevronDownIcon, ChevronRightIcon } from 'lucide-react'
import { cn } from '@/ui/cn'
import { IconButton } from '@/ui/Button'
import { RowButton } from '@/ui/kit'

export type LayerTreeItem = {
  id: string
  parentId: string | null
  name: string
  icon?: ReactNode
  muted?: boolean
  description?: string
  actions?: ReactNode
}

type TreeRow = { item: LayerTreeItem; level: number; branch: boolean }

export function visibleLayerRows(items: readonly LayerTreeItem[], collapsed: ReadonlySet<string>): TreeRow[] {
  const known = new Set(items.map((item) => item.id))
  const children = new Map<string | null, LayerTreeItem[]>()
  for (const item of items) {
    const parent = item.parentId && known.has(item.parentId) ? item.parentId : null
    const list = children.get(parent)
    if (list) list.push(item)
    else children.set(parent, [item])
  }
  const queue = (children.get(null) ?? []).map((item) => ({ item, level: 1 })).reverse()
  const output: TreeRow[] = []
  const seen = new Set<string>()
  while (queue.length) {
    const next = queue.pop()
    if (!next || seen.has(next.item.id)) continue
    seen.add(next.item.id)
    const descendants = children.get(next.item.id)
    output.push({ ...next, branch: Boolean(descendants?.length) })
    if (!collapsed.has(next.item.id) && descendants) {
      for (let i = descendants.length - 1; i >= 0; i--) queue.push({ item: descendants[i], level: next.level + 1 })
    }
  }
  return output
}

const indent = ['pl-0', 'pl-2', 'pl-4', 'pl-6', 'pl-8']

type Props = {
  items: readonly LayerTreeItem[]
  selected: string | null
  label: string
  expandLabel: (name: string) => string
  collapseLabel: (name: string) => string
  onSelect: (id: string) => void
}

export function LayersTree({ items, selected, label, expandLabel, collapseLabel, onSelect }: Props) {
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(() => new Set())
  const [focused, setFocused] = useState<string | null>(null)
  const controls = useRef(new Map<string, HTMLButtonElement>())
  const rows = visibleLayerRows(items, collapsed)
  const hasBranches = rows.some((row) => row.branch)
  const active = rows.find(({ item }) => item.id === focused)?.item.id
    ?? rows.find(({ item }) => item.id === selected)?.item.id
    ?? rows[0]?.item.id
  function toggle(id: string) {
    const next = new Set(collapsed)
    if (next.has(id)) next.delete(id)
    else next.add(id)
    setCollapsed(next)
  }
  function focus(id: string | undefined) {
    if (id) controls.current.get(id)?.focus()
  }
  function keys(event: KeyboardEvent, index: number, row: TreeRow) {
    const key = event.key
    if (key === 'ArrowDown') focus(rows[index + 1]?.item.id)
    else if (key === 'ArrowUp') focus(rows[index - 1]?.item.id)
    else if (key === 'Home') focus(rows[0]?.item.id)
    else if (key === 'End') focus(rows.at(-1)?.item.id)
    else if (key === 'ArrowRight' && row.branch) {
      if (collapsed.has(row.item.id)) toggle(row.item.id)
      else focus(rows[index + 1]?.item.id)
    } else if (key === 'ArrowLeft') {
      if (row.branch && !collapsed.has(row.item.id)) toggle(row.item.id)
      else focus(row.item.parentId ?? undefined)
    } else return
    event.preventDefault()
  }
  return (
    <ul role="tree" aria-label={label} className="m-0 grid list-none gap-0.5 p-0">
      {rows.map((row, index) => {
        const { item, branch, level } = row
        const folded = collapsed.has(item.id)
        const name = item.name.trim() || item.id
        return (
          <li key={item.id} role="none" className={cn('group/layer flex min-w-0 items-center rounded-sm', indent[Math.min(level - 1, indent.length - 1)], selected === item.id && 'bg-selected')}>
            {branch ? (
              <IconButton
                small tip={false} tabIndex={-1} className="size-5 shrink-0"
                icon={folded ? ChevronRightIcon : ChevronDownIcon}
                label={folded ? expandLabel(name) : collapseLabel(name)}
                onClick={() => toggle(item.id)}
              />
            ) : hasBranches ? <span aria-hidden className="w-5 shrink-0" /> : null}
            <RowButton
              ref={(element) => { if (element) controls.current.set(item.id, element); else controls.current.delete(item.id) }}
              role="treeitem" aria-level={level} aria-expanded={branch ? !folded : undefined} aria-selected={selected === item.id}
              tabIndex={active === item.id ? 0 : -1}
              onFocus={() => setFocused(item.id)}
              onKeyDown={(event) => keys(event, index, row)}
              onClick={() => onSelect(item.id)}
              aria-label={name}
              aria-description={item.description}
              title={name}
              className={cn('flex-1 gap-1.5 px-1.5', selected === item.id && 'text-selected-foreground hover:bg-selected', item.muted && 'text-muted-foreground')}
            >
              {item.icon}
              <span className="min-w-0 flex-1 truncate">{name}</span>
            </RowButton>
            {item.actions}
          </li>
        )
      })}
    </ul>
  )
}
