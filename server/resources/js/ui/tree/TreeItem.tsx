import { useEffect, useEffectEvent, type DragEvent, type HTMLAttributes, type KeyboardEvent, type MouseEvent, type ReactNode } from 'react'
import { PlusIcon } from 'lucide-react'
import { ExpandButton } from '../StateButtons'
import { IconButton } from '../Button'
import { Icon } from '../Icon'
import { cn } from '../cn'
import { useReveal } from '../hooks/useReveal'
import { navItemClass } from '../NavItem'
import { zoneAt, type TreeNode, type TreeRow, type TreeZone } from './model'

export type SortableTreeLabels = { tree: string; expand: string; collapse: string; untitled: string; addChild: string; moveKeys: string }

type Props = {
  row: TreeRow
  labels: SortableTreeLabels
  isCurrent: boolean
  isReachable: boolean
  sortable: boolean
  over: TreeZone | null
  register: (key: string, element: HTMLElement | null) => (() => void) | undefined
  onFocus: (key: string) => void
  onKeyDown: (event: KeyboardEvent<HTMLElement>, row: TreeRow) => void
  onOpen: (key: string) => void
  onToggle: (key: string, open: boolean) => void
  onLoad?: (key: string) => void
  onAdd?: (parentKey: string) => void
  menu?: ReactNode
  lifted?: boolean
  touch?: Pick<HTMLAttributes<HTMLElement>, 'onTouchStart' | 'onTouchMove' | 'onTouchEnd' | 'onTouchCancel'>
  onDragStart: (event: DragEvent<HTMLElement>, node: TreeNode) => void
  onDragOver: (event: DragEvent<HTMLElement>, node: TreeNode, zone: TreeZone) => void
  onDragLeave: () => void
  onDrop: (event: DragEvent<HTMLElement>, node: TreeNode, zone: TreeZone) => void
}

const ZONE_CLASS: Record<TreeZone, string> = {
  inside: 'rounded-md ring-2 ring-primary',
  before: 'before:absolute before:inset-x-0 before:top-0 before:z-10 before:h-0.5 before:bg-primary',
  after: 'after:absolute after:inset-x-0 after:bottom-0 after:z-10 after:h-0.5 after:bg-primary',
}

function zoneOf(event: DragEvent<HTMLElement>): TreeZone {
  const box = event.currentTarget.getBoundingClientRect()
  return zoneAt(event.clientY - box.top, box.height)
}

const BESIDE_THE_PAGE = 'nav, aside, [role="dialog"]'

function nameWhenCut(element: HTMLElement, name: string): void {
  if (element.scrollWidth > element.clientWidth) element.setAttribute('title', name)
  else element.removeAttribute('title')
}

function ownKeys(event: KeyboardEvent<HTMLElement>): void {
  if (event.key === 'Enter' || event.key === ' ') event.stopPropagation()
}

export function TreeItem({ row, labels, isCurrent, isReachable, sortable, over, register, onFocus, onKeyDown, onOpen, onToggle, onLoad, onAdd, menu, lifted, touch, onDragStart, onDragOver, onDragLeave, onDrop }: Props) {
  const { node, depth, open } = row
  const title = node.title || labels.untitled
  const revealRef = useReveal<HTMLDivElement>(isCurrent, BESIDE_THE_PAGE)
  const load = useEffectEvent((key: string) => onLoad?.(key))
  useEffect(() => {
    if (row.isWaiting) load(node.key)
  }, [node.key, row.isWaiting])
  const follow = (event: MouseEvent<HTMLElement>) => {
    if (event.metaKey || event.ctrlKey || event.shiftKey) return
    event.preventDefault()
    onOpen(node.key)
  }
  const face = (
    <>
      <span aria-hidden className="inline-flex w-4 shrink-0 justify-center text-base leading-none">{node.icon ? <Icon icon={node.icon} size={14} className="text-muted-foreground" /> : (node.emoji ?? '')}</span>
      <span data-slot="tree-name" onMouseEnter={(event) => nameWhenCut(event.currentTarget, title)} className={cn('flex-1 truncate', node.muted && 'text-subtle italic')}>{title}</span>
    </>
  )
  const faceClass = 'flex h-full min-w-0 flex-1 items-center gap-1 text-inherit no-underline outline-none'
  return (
    <div
      ref={(element) => {
        revealRef.current = element
        return register(node.key, element)
      }}
      role="treeitem"
      data-tree-key={node.key}
      {...touch}
      aria-label={title}
      aria-level={depth + 1}
      aria-posinset={row.position}
      aria-setsize={row.count}
      aria-expanded={node.hasChildren ? open : undefined}
      aria-selected={isCurrent}
      aria-current={isCurrent ? 'page' : undefined}
      aria-busy={row.isWaiting || undefined}
      tabIndex={isReachable ? 0 : -1}
      onFocus={() => onFocus(node.key)}
      onKeyDown={(event) => onKeyDown(event, row)}
      draggable={sortable}
      onDragStart={(event) => onDragStart(event, node)}
      onDragOver={(event) => onDragOver(event, node, zoneOf(event))}
      onDragLeave={onDragLeave}
      onDrop={(event) => onDrop(event, node, zoneOf(event))}
      className={cn(navItemClass, 'group/row relative cursor-pointer gap-1', lifted && 'bg-selected opacity-60', sortable && 'select-none [-webkit-touch-callout:none]', over && ZONE_CLASS[over])}
      style={{ paddingLeft: 4 + depth * 12 }}
    >
      <span className="inline-flex h-5 w-4 shrink-0 items-center justify-center" onKeyDown={ownKeys}>
        {node.hasChildren ? (
          <ExpandButton dense open={open} tip={false} tabIndex={-1} label={open ? labels.collapse : labels.expand} onClick={() => onToggle(node.key, !open)} />
        ) : null}
      </span>
      {node.href === undefined ? (
        <span onClick={follow} className={faceClass}>{face}</span>
      ) : (
        <a href={node.href} tabIndex={-1} draggable={false} onClick={follow} className={faceClass}>{face}</a>
      )}
      {menu ? (
        <span onKeyDown={ownKeys} className="shrink-0 can-hover:w-0 can-hover:overflow-hidden can-hover:group-focus-within/row:w-auto can-hover:group-hover/row:w-auto has-data-[state=open]:w-auto">
          {menu}
        </span>
      ) : null}
      {onAdd ? (
        <span onKeyDown={ownKeys} className="shrink-0 can-hover:w-0 can-hover:overflow-hidden can-hover:group-focus-within/row:w-auto can-hover:group-hover/row:w-auto has-data-[state=open]:w-auto">
          <IconButton small tabIndex={isReachable ? 0 : -1} icon={PlusIcon} label={labels.addChild} onClick={() => onAdd(node.key)} />
        </span>
      ) : null}
    </div>
  )
}
