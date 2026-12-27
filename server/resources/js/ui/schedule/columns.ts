export type PackItem = { id: string; start: number; end: number }
export type Placement = { id: string; left: number; width: number }
export type Gathered = { ids: string[]; start: number; end: number; left: number; width: number }
export type Packed = { placements: Placement[]; gathered: Gathered[] }
export type Room = { minLength: number; titleLength: number; capacity: number }

type Placed = { item: PackItem; end: number; column: number }

const FEWEST_COLUMNS = 2
const LAST_CASCADE_SHARE = 0.5

function comparePackItems(a: PackItem, b: PackItem): number {
  if (a.start !== b.start) return a.start - b.start
  const lengthA = a.end - a.start
  const lengthB = b.end - b.start
  if (lengthA !== lengthB) return lengthB - lengthA
  return a.id < b.id ? -1 : a.id > b.id ? 1 : 0
}

function assignColumns(cluster: ReadonlyArray<Omit<Placed, 'column'>>): Placed[] {
  const ends: number[] = []
  return cluster.map((entry) => {
    const free = ends.findIndex((end) => end <= entry.item.start)
    const column = free === -1 ? ends.length : free
    ends[column] = entry.end
    return { ...entry, column }
  })
}

const overlaps = (a: Placed, b: Placed) => a.item.start < b.end && b.item.start < a.end

function coversTitle(over: Placed, under: Placed, titleLength: number): boolean {
  return overlaps(over, under) && over.item.start < under.item.start + titleLength
}

const countOf = (placed: readonly Placed[]) => placed.reduce((most, entry) => Math.max(most, entry.column + 1), 0)

function sideBySide(shown: readonly Placed[], blocking: readonly Placed[], columns: number, titleLength: number): Placement[] {
  return shown.map((entry) => {
    const next = blocking.filter((other) => other.column > entry.column && coversTitle(other, entry, titleLength)).reduce((nearest, other) => Math.min(nearest, other.column), columns)
    return { id: entry.item.id, left: entry.column / columns, width: (next - entry.column) / columns }
  })
}

function isStaggered(placed: readonly Placed[], titleLength: number): boolean {
  return placed.every((later, at) => placed.slice(0, at).every((earlier) => !overlaps(later, earlier) || (later.column > earlier.column && !coversTitle(later, earlier, titleLength))))
}

function cascade(placed: readonly Placed[], columns: number): Placement[] {
  const step = (1 - LAST_CASCADE_SHARE) / (columns - 1)
  return placed.map(({ item, column }) => ({ id: item.id, left: column * step, width: 1 - column * step }))
}

function gather(rest: readonly Placed[], columns: number): Gathered[] {
  const place = { left: (columns - 1) / columns, width: 1 / columns }
  return rest.reduce<Gathered[]>((groups, { item, end }) => {
    const last = groups.at(-1)
    if (!last || item.start >= last.end) return [...groups, { ...place, ids: [item.id], start: item.start, end }]
    return [...groups.slice(0, -1), { ...last, ids: [...last.ids, item.id], end: Math.max(last.end, end) }]
  }, [])
}

function placeCluster(cluster: ReadonlyArray<Omit<Placed, 'column'>>, { titleLength, capacity }: Room): Packed {
  const placed = assignColumns(cluster)
  const columns = countOf(placed)
  if (columns <= capacity) return { placements: sideBySide(placed, placed, columns, titleLength), gathered: [] }
  if (isStaggered(placed, titleLength)) return { placements: cascade(placed, columns), gathered: [] }
  const last = capacity - 1
  const rest = placed.filter((entry) => entry.column >= last)
  return {
    placements: sideBySide(placed.filter((entry) => entry.column < last), placed.map((entry) => ({ ...entry, column: Math.min(entry.column, last) })), capacity, titleLength),
    gathered: gather(rest, capacity),
  }
}

export function packColumns(items: readonly PackItem[], room: Room): Packed {
  const sorted = [...items].sort(comparePackItems).map((item) => ({ item, end: Math.max(item.end, item.start + room.minLength) }))
  const clusters: Array<{ entries: typeof sorted; end: number }> = []
  for (const entry of sorted) {
    const open = clusters.at(-1)
    if (open && entry.item.start < open.end) {
      open.entries.push(entry)
      open.end = Math.max(open.end, entry.end)
    } else clusters.push({ entries: [entry], end: entry.end })
  }
  const packed = clusters.map((cluster) => placeCluster(cluster.entries, { ...room, capacity: Math.max(FEWEST_COLUMNS, room.capacity) }))
  return { placements: packed.flatMap(({ placements }) => placements), gathered: packed.flatMap(({ gathered }) => gathered) }
}
