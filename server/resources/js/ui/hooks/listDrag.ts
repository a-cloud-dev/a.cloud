import type { DragEvent } from 'react'
import type { ListShape } from '../listMove'
import { showDragLabel } from './dnd'

let dragged: { group: string; items: readonly string[] } | null = null

const holders = (group: string) => [...document.querySelectorAll<HTMLElement>('[data-list-group]')].filter((holder) => holder.dataset.listGroup === group)

const rows = (holder: HTMLElement, selector = '[data-item]') => [...holder.querySelectorAll<HTMLElement>(selector)].flatMap((row) => (row.dataset.item === undefined ? [] : [row.dataset.item]))

export function listsOf(group: string): ListShape[] {
  return holders(group).map((holder) => ({ key: holder.dataset.list ?? '', label: holder.dataset.label ?? '', items: rows(holder) }))
}

export function movingWith(group: string, item: string): string[] {
  const checked = holders(group).flatMap((holder) => rows(holder, '[data-item][data-checked]'))
  return checked.includes(item) ? checked : [item]
}

export function startListDrag(event: DragEvent, group: string, item: string, title: string): void {
  const items = movingWith(group, item)
  dragged = { group, items }
  event.dataTransfer.effectAllowed = 'move'
  event.dataTransfer.setData('text/plain', title)
  if (items.length > 1) showDragLabel(event, title, items.length)
}

export function draggedOver(group: string): readonly string[] | null {
  return dragged?.group === group ? dragged.items : null
}

export function endListDrag(): void {
  dragged = null
}
