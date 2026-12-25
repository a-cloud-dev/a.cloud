import { useRef, useState, type DragEvent, type KeyboardEvent, type ReactNode } from 'react'
import { showDragLabel } from './hooks/dnd'
import { useFocusRegistry } from './hooks/useFocusRegistry'
import { useTouchLock } from './hooks/useTouchLock'
import { useTouchCarry } from './tree/useTouchCarry'
import { dropMove, rowsOf, stepMove, zoneAt, type TreeMove, type TreeNode, type TreeRow, type TreeStep, type TreeZone } from './tree/model'
import { TreeItem, type SortableTreeLabels } from './tree/TreeItem'

export type { SortableTreeLabels, TreeMove, TreeNode }

export type SortableTreeProps = {
  nodes: readonly TreeNode[]
  openKeys: readonly string[]
  currentKey?: string | null
  labels: SortableTreeLabels
  onOpen: (key: string) => void
  onToggle: (key: string, open: boolean) => void
  onLoad?: (key: string) => void
  onMove?: (move: TreeMove) => void
  onAdd?: (parentKey: string) => void
  menu?: (node: TreeNode, isReachable: boolean) => ReactNode
}

type Drag = { key: string; over: { key: string; zone: TreeZone } | null }

const STEPS: Partial<Record<string, TreeStep>> = { ArrowUp: 'up', ArrowDown: 'down', ArrowRight: 'in', ArrowLeft: 'out' }

export function SortableTree({ nodes, openKeys, currentKey = null, labels, onOpen, onToggle, onLoad, onMove, onAdd, menu }: SortableTreeProps) {
  const [focused, setFocused] = useState<string | null>(null)
  const [drag, setDrag] = useState<Drag | null>(null)
  const items = useFocusRegistry()
  const treeRef = useRef<HTMLDivElement>(null)
  useTouchLock(treeRef, () => drag !== null)
  const rows = rowsOf(nodes, openKeys)
  const reachable = [focused, currentKey].find((key) => rows.some((row) => row.node.key === key)) ?? rows[0]?.node.key
  const move = (next: TreeMove | null) => {
    if (!next || !onMove) return
    if (next.parentKey !== null && !openKeys.includes(next.parentKey)) onToggle(next.parentKey, true)
    onMove(next)
  }
  const go = (event: KeyboardEvent<HTMLElement>, key: string | undefined) => {
    event.preventDefault()
    if (key !== undefined) items.focus(key)
  }
  const press = (event: KeyboardEvent<HTMLElement>, row: TreeRow) => {
    const { node, open } = row
    if (event.altKey || event.ctrlKey || event.metaKey) return
    const step = STEPS[event.key]
    if (event.shiftKey && step && onMove) {
      event.preventDefault()
      items.follow(node.key)
      move(stepMove(nodes, node, step))
      return
    }
    const index = rows.findIndex((entry) => entry.node.key === node.key)
    if (event.key === 'ArrowDown') go(event, rows[index + 1]?.node.key)
    else if (event.key === 'ArrowUp') go(event, rows[index - 1]?.node.key)
    else if (event.key === 'Home') go(event, rows[0]?.node.key)
    else if (event.key === 'End') go(event, rows.at(-1)?.node.key)
    else if (event.key === 'ArrowRight') {
      if (node.hasChildren && !open) onToggle(node.key, true)
      go(event, open && rows[index + 1]?.node.parentKey === node.key ? rows[index + 1]?.node.key : undefined)
    } else if (event.key === 'ArrowLeft') {
      if (open) onToggle(node.key, false)
      go(event, open ? undefined : (node.parentKey ?? undefined))
    } else if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault()
      onOpen(node.key)
    }
  }
  const start = (event: DragEvent, node: TreeNode) => {
    event.dataTransfer.effectAllowed = 'move'
    event.dataTransfer.setData('text/plain', node.title)
    showDragLabel(event, node.title || labels.untitled)
    setDrag({ key: node.key, over: null })
  }
  const hover = (event: DragEvent, node: TreeNode, zone: TreeZone) => {
    if (!drag) return
    const isPossible = dropMove(nodes, drag.key, node, zone) !== null
    if (isPossible) event.preventDefault()
    setDrag({ key: drag.key, over: isPossible ? { key: node.key, zone } : null })
  }
  const drop = (event: DragEvent, node: TreeNode, zone: TreeZone) => {
    if (!drag) return
    event.preventDefault()
    move(dropMove(nodes, drag.key, node, zone))
    setDrag(null)
  }
  const carried = useTouchCarry({
    lift: (key) => setDrag({ key, over: null }),
    over: (spot) => {
      const node = spot && rows.find((row) => row.node.key === spot.key)?.node
      if (!drag || !node) return
      const zone = zoneAt(spot.offset, spot.height)
      setDrag({ key: drag.key, over: dropMove(nodes, drag.key, node, zone) ? { key: node.key, zone } : null })
    },
    drop: () => {
      const node = rows.find((row) => row.node.key === drag?.over?.key)?.node
      if (drag?.over && node) move(dropMove(nodes, drag.key, node, drag.over.zone))
      setDrag(null)
    },
    cancel: () => setDrag(null),
  })
  return (
    <div ref={treeRef} role="tree" aria-label={labels.tree} aria-description={onMove ? labels.moveKeys : undefined} onDragEnd={() => setDrag(null)} className="flex flex-col gap-px pb-2">
      {rows.map((row) => (
        <TreeItem
          key={row.node.key}
          row={row}
          labels={labels}
          isCurrent={row.node.key === currentKey}
          isReachable={row.node.key === reachable}
          sortable={onMove !== undefined}
          over={drag?.over?.key === row.node.key ? drag.over.zone : null}
          register={items.register}
          onFocus={setFocused}
          onKeyDown={press}
          onOpen={onOpen}
          onToggle={onToggle}
          onLoad={onLoad}
          onAdd={onAdd}
          menu={menu?.(row.node, row.node.key === reachable)}
          lifted={drag?.key === row.node.key}
          touch={onMove ? carried.touch(row.node.key) : undefined}
          onDragStart={(event, node) => (carried.isCarrying() ? event.preventDefault() : start(event, node))}
          onDragOver={hover}
          onDragLeave={() => setDrag(drag && { key: drag.key, over: null })}
          onDrop={drop}
        />
      ))}
    </div>
  )
}
