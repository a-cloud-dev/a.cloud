export type ListShape = { key: string; label: string; items: readonly string[] }

export type ListMove = { items: string[]; list: string; before: string | null }

export type Step = 'up' | 'down'

export function moveTo(lists: readonly ListShape[], moving: readonly string[], list: string, before: string | null): ListMove | null {
  const target = lists.find((each) => each.key === list)
  if (!target || moving.length === 0) return null
  const chosen = new Set(moving)
  const rest = target.items.slice(before === null ? target.items.length : Math.max(0, target.items.indexOf(before)))
  const settled = rest.find((item) => !chosen.has(item)) ?? null
  const remaining = target.items.filter((item) => !chosen.has(item))
  const at = settled === null ? remaining.length : remaining.indexOf(settled)
  const result = [...remaining.slice(0, at), ...moving, ...remaining.slice(at)]
  const same = result.length === target.items.length && result.every((item, index) => item === target.items[index])
  return same ? null : { items: [...moving], list, before: settled }
}

export function stepMove(lists: readonly ListShape[], moving: readonly string[], step: Step): ListMove | null {
  const chosen = new Set(moving)
  const at = lists.findIndex((each) => each.items.some((item) => chosen.has(item)))
  const list = lists[at]
  if (!list) return null
  const inside = list.items.flatMap((item, index) => (chosen.has(item) ? [index] : []))
  if (step === 'up') {
    const above = list.items.slice(0, inside[0]).findLast((item) => !chosen.has(item))
    if (above !== undefined) return moveTo(lists, moving, list.key, above)
    const previous = lists[at - 1]
    return previous ? moveTo(lists, moving, previous.key, null) : null
  }
  const below = list.items.slice((inside.at(-1) ?? 0) + 1)
  if (below.length > 0) return moveTo(lists, moving, list.key, below[1] ?? null)
  const next = lists[at + 1]
  return next ? moveTo(lists, moving, next.key, next.items[0] ?? null) : null
}

export function withRange(items: readonly string[], selected: readonly string[], anchor: string | null, item: string, checked: boolean): string[] {
  const from = anchor === null ? -1 : items.indexOf(anchor)
  const to = items.indexOf(item)
  const span = from < 0 || to < 0 ? [item] : items.slice(Math.min(from, to), Math.max(from, to) + 1)
  const touched = new Set(span)
  const kept = selected.filter((each) => !touched.has(each))
  return checked ? [...kept, ...span] : kept
}

export function movedRows<R>(rows: readonly R[], list: string, moves: readonly ListMove[], itemOf: (row: R) => string | undefined, rowOf: (item: string) => R | undefined): readonly R[] {
  return moves.reduce((shown, move) => {
    const moving = new Set(move.items)
    const rest = shown.filter((row) => !moving.has(itemOf(row) ?? ''))
    if (move.list !== list) return rest
    const at = move.before === null ? -1 : rest.findIndex((row) => itemOf(row) === move.before)
    const added = move.items.flatMap((item) => rowOf(item) ?? [])
    return at < 0 ? [...rest, ...added] : [...rest.slice(0, at), ...added, ...rest.slice(at)]
  }, rows)
}
