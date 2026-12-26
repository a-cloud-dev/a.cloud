export type Selection = {
  ids: ReadonlySet<number>
  anchor: number | null
  focus: number | null
}

export const emptySelection: Selection = { ids: new Set(), anchor: null, focus: null }

type ClickModifiers = { shift: boolean; toggle: boolean }

export function selectOnly(id: number): Selection {
  return { ids: new Set([id]), anchor: id, focus: id }
}

export function toggle(selection: Selection, id: number): Selection {
  const ids = new Set(selection.ids)
  if (ids.has(id)) ids.delete(id)
  else ids.add(id)
  return { ids, anchor: id, focus: id }
}

function selectRange(selection: Selection, ordered: readonly number[], to: number, keepExisting: boolean): Selection {
  const anchor = selection.anchor !== null && ordered.includes(selection.anchor) ? selection.anchor : to
  const from = ordered.indexOf(anchor)
  const end = ordered.indexOf(to)
  if (from < 0 || end < 0) return selectOnly(to)
  const [low, high] = from <= end ? [from, end] : [end, from]
  const ids = new Set(keepExisting ? selection.ids : [])
  for (const id of ordered.slice(low, high + 1)) ids.add(id)
  return { ids, anchor, focus: to }
}

export function selectAll(ordered: readonly number[]): Selection {
  return { ids: new Set(ordered), anchor: ordered[0] ?? null, focus: ordered[0] ?? null }
}

export function selectMany(ids: Iterable<number>, base: Selection | null = null): Selection {
  const merged = new Set(base?.ids ?? [])
  let last: number | null = base?.focus ?? null
  for (const id of ids) {
    merged.add(id)
    last = id
  }
  return { ids: merged, anchor: last, focus: last }
}

export function applyClick(selection: Selection, ordered: readonly number[], id: number, modifiers: ClickModifiers): Selection {
  if (modifiers.shift) return selectRange(selection, ordered, id, modifiers.toggle)
  if (modifiers.toggle) return toggle(selection, id)
  return selectOnly(id)
}

type MoveMode = 'select' | 'extend' | 'focus'

export function moveFocus(selection: Selection, id: number, ordered: readonly number[], mode: MoveMode): Selection {
  switch (mode) {
    case 'extend':
      return selectRange(selection, ordered, id, false)
    case 'focus':
      return { ...selection, focus: id }
    case 'select':
      return selectOnly(id)
  }
}

export function prune(selection: Selection, existing: ReadonlySet<number>): Selection {
  const ids = new Set([...selection.ids].filter((id) => existing.has(id)))
  const anchor = selection.anchor !== null && existing.has(selection.anchor) ? selection.anchor : null
  const focus = selection.focus !== null && existing.has(selection.focus) ? selection.focus : null
  if (ids.size === selection.ids.size && anchor === selection.anchor && focus === selection.focus) return selection
  return { ids, anchor, focus }
}

export type SelectionEvent =
  | { type: 'click'; id: number; ordered: readonly number[]; modifiers: ClickModifiers }
  | { type: 'move'; id: number; ordered: readonly number[]; mode: MoveMode }
  | { type: 'selectAll'; ordered: readonly number[] }
  | { type: 'marquee'; ids: readonly number[]; base: Selection | null }
  | { type: 'contextTarget'; id: number }
  | { type: 'clear' }

export function reduceSelection(selection: Selection, event: SelectionEvent): Selection {
  switch (event.type) {
    case 'click':
      return applyClick(selection, event.ordered, event.id, event.modifiers)
    case 'move':
      return moveFocus(selection, event.id, event.ordered, event.mode)
    case 'selectAll':
      return selectAll(event.ordered)
    case 'marquee':
      return selectMany(event.ids, event.base)
    case 'contextTarget':
      return selection.ids.has(event.id) ? selection : selectOnly(event.id)
    case 'clear':
      return selection.ids.size === 0 && selection.focus === null ? selection : emptySelection
  }
}
