export type PackItem = { id: string; start: number; end: number }
type Share = { left: number; width: number }
type Placement = Share & { id: string }
type Gathered = Share & { ids: string[]; start: number; end: number }
type Packed = { placements: Placement[]; gathered: Gathered[] }
export type Room = { minLength: number; titleLength: number; capacity: number }

type Span = { start: number; end: number }
type Entry = { item: PackItem; end: number }
type Placed = Entry & { column: number }
type Group = { entries: Entry[]; end: number; lastStart: number; depth: number }
type Spot = Share & Span

const FEWEST_COLUMNS = 2
const LAPPED_SHARE = 0.25
const LAST_SHARE = 0.4
const ROUNDING = 1e-9

function comparePackItems(a: PackItem, b: PackItem): number {
  if (a.start !== b.start) return a.start - b.start
  const lengthA = a.end - a.start
  const lengthB = b.end - b.start
  if (lengthA !== lengthB) return lengthB - lengthA
  return a.id < b.id ? -1 : a.id > b.id ? 1 : 0
}

const startOf = ({ entries }: Group) => entries[0]?.item.start ?? 0
const overlaps = (a: Span, b: Span) => a.start < b.end && b.start < a.end
const spanOf = ({ item, end }: Entry): Span => ({ start: item.start, end })
const groupSpan = (group: Group): Span => ({ start: startOf(group), end: group.end })

function groupsOf(sorted: readonly Entry[], titleLength: number): Group[] {
  const groups: Group[] = []
  for (const entry of sorted) {
    const { start } = entry.item
    const open = groups.at(-1)
    if (open && start < open.end && start < open.lastStart + titleLength) {
      groups[groups.length - 1] = { ...open, entries: [...open.entries, entry], end: Math.max(open.end, entry.end), lastStart: start }
      continue
    }
    const depth = groups.filter((group) => start < group.end).reduce((deepest, group) => Math.max(deepest, group.depth + 1), 0)
    groups.push({ entries: [entry], end: entry.end, lastStart: start, depth })
  }
  return groups
}

function assignColumns(entries: readonly Entry[]): Placed[] {
  const ends: number[] = []
  return entries.map((entry) => {
    const free = ends.findIndex((end) => end <= entry.item.start)
    const column = free === -1 ? ends.length : free
    ends[column] = entry.end
    return { ...entry, column }
  })
}

function coversTitle(over: Placed, under: Placed, titleLength: number): boolean {
  return overlaps(spanOf(over), spanOf(under)) && over.item.start < under.item.start + titleLength
}

function sideBySide(shown: readonly Placed[], blocking: readonly Placed[], columns: number, titleLength: number): Placement[] {
  return shown.map((entry) => {
    const next = blocking.filter((other) => other.column > entry.column && coversTitle(other, entry, titleLength)).reduce((nearest, other) => Math.min(nearest, other.column), columns)
    return { id: entry.item.id, left: entry.column / columns, width: (next - entry.column) / columns }
  })
}

function gather(rest: readonly Placed[], columns: number): Gathered[] {
  const place = { left: (columns - 1) / columns, width: 1 / columns }
  return rest.reduce<Gathered[]>((groups, { item, end }) => {
    const last = groups.at(-1)
    if (!last || item.start >= last.end) return [...groups, { ...place, ids: [item.id], start: item.start, end }]
    return [...groups.slice(0, -1), { ...last, ids: [...last.ids, item.id], end: Math.max(last.end, end) }]
  }, [])
}

function placeGroup({ entries }: Group, capacity: number, titleLength: number): Packed {
  const placed = assignColumns(entries)
  const columns = placed.reduce((most, entry) => Math.max(most, entry.column + 1), 0)
  if (columns <= capacity) return { placements: sideBySide(placed, placed, columns, titleLength), gathered: [] }
  const last = capacity - 1
  return {
    placements: sideBySide(placed.filter((entry) => entry.column < last), placed.map((entry) => ({ ...entry, column: Math.min(entry.column, last) })), capacity, titleLength),
    gathered: gather(placed.filter((entry) => entry.column >= last), capacity),
  }
}

function from<T extends Share>(edge: number, place: T): T {
  return edge === 0 ? place : { ...place, left: edge + place.left * (1 - edge), width: place.width * (1 - edge) }
}

const isBeside = (one: Share, other: Share) => one.left + one.width <= other.left + ROUNDING || other.left + other.width <= one.left + ROUNDING

function uncovered(rest: Gathered, spots: readonly Spot[]): Gathered {
  const later = spots.filter((spot) => spot.start > rest.start && !isBeside(spot, rest))
  return { ...rest, end: later.reduce((nearest, { start }) => Math.min(nearest, start), rest.end) }
}

export function packColumns(items: readonly PackItem[], { minLength, titleLength, capacity }: Room): Packed {
  const sorted = [...items].sort(comparePackItems).map((item) => ({ item, end: Math.max(item.end, item.start + minLength) }))
  const groups = groupsOf(sorted, titleLength)
  const deepest = groups.reduce((most, { depth }) => Math.max(most, depth), 1)
  const step = Math.min(LAPPED_SHARE, 1 - LAST_SHARE ** (1 / deepest))
  const ends = new Map(sorted.map((entry) => [entry.item.id, spanOf(entry)]))
  const spots: Spot[] = []
  const packed = groups.map((group): Packed => {
    const under = spots.filter((spot) => overlaps(spot, groupSpan(group)))
    const edge = under.reduce((furthest, { left, width }) => Math.max(furthest, Math.min(left + width * step, 1 - LAST_SHARE)), 0)
    const { placements, gathered } = placeGroup(group, Math.max(FEWEST_COLUMNS, Math.floor(capacity * (1 - edge))), titleLength)
    const found = { placements: placements.map((place) => from(edge, place)), gathered: gathered.map((place) => from(edge, place)) }
    spots.push(...found.placements.flatMap((place) => ({ ...place, ...(ends.get(place.id) ?? { start: 0, end: 0 }) })), ...found.gathered)
    return found
  })
  return { placements: packed.flatMap(({ placements }) => placements), gathered: packed.flatMap(({ gathered }) => gathered.map((rest) => uncovered(rest, spots))) }
}
