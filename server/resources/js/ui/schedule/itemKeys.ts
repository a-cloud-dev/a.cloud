import type { KeyboardEvent } from 'react'
import type { FocusRegistry } from '../hooks/useFocusRegistry'
import { MINUTES_PER_DAY } from './geometry'
import { byStart, intervalOfSpan, spanOfInterval, type Item } from './items'
import type { Interval } from './machine'
import type { ScheduleGridProps } from './types'

const STEP_MINUTES = 15

export function nudged(base: Interval, arrow: string, resize: boolean): Interval {
  const sign = arrow === 'ArrowLeft' || arrow === 'ArrowUp' ? -1 : 1
  const horizontal = arrow === 'ArrowLeft' || arrow === 'ArrowRight'
  const smallest = base.allDay ? MINUTES_PER_DAY : STEP_MINUTES
  if (resize) return { ...base, end: Math.max(base.start + smallest, base.end + sign * smallest) }
  const step = sign * (horizontal ? MINUTES_PER_DAY : smallest)
  return { ...base, start: base.start + step, end: base.end + step }
}

type Params = Pick<ScheduleGridProps, 'onSelect' | 'onOpen' | 'onChange' | 'onDelete'> & { items: readonly Item[]; zone: string; registry: FocusRegistry }

export function itemKeyHandler({ items, zone, registry, onSelect, onOpen, onChange, onDelete }: Params) {
  const focusBy = (current: Item, step: number) => {
    const sorted = [...items].sort(byStart)
    const target = sorted[sorted.findIndex((candidate) => candidate.key === current.key) + step]
    if (!target) return
    onSelect?.(target.key)
    registry.focus(target.key)
  }
  return (item: Item, event: KeyboardEvent<HTMLElement>) => {
    const { key, entry } = item
    const arrow = event.key.startsWith('Arrow')
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault()
      const element = event.target instanceof Element ? (event.target.closest('[data-occ]') ?? event.target) : event.currentTarget
      const box = element.getBoundingClientRect()
      onOpen?.(key, { x: box.left + 40, y: box.top + 20 })
    } else if ((event.key === 'Delete' || event.key === 'Backspace') && entry.editable) {
      event.preventDefault()
      onDelete?.(key)
    } else if (arrow && event.shiftKey && entry.editable && onChange) {
      event.preventDefault()
      registry.follow(key)
      const next = nudged(intervalOfSpan(entry, zone), event.key, event.altKey)
      onChange(key, spanOfInterval(next, zone), { kind: event.altKey ? 'resize' : 'move', copy: false })
    } else if (arrow) {
      event.preventDefault()
      focusBy(item, event.key === 'ArrowLeft' || event.key === 'ArrowUp' ? -1 : 1)
    } else if (event.key === 'Escape') {
      onSelect?.(null)
    }
  }
}
