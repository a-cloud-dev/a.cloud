export type PackItem = { id: string; start: number; end: number }
export type Placement = { id: string; column: number; columns: number; span: number }

export function comparePackItems(a: PackItem, b: PackItem): number {
  if (a.start !== b.start) return a.start - b.start
  const lengthA = a.end - a.start
  const lengthB = b.end - b.start
  if (lengthA !== lengthB) return lengthB - lengthA
  return a.id < b.id ? -1 : a.id > b.id ? 1 : 0
}

type Effective = { item: PackItem; end: number }

function overlapsAny(column: Effective[], entry: Effective): boolean {
  return column.some((other) => other.item.start < entry.end && entry.item.start < other.end)
}

function placeCluster(cluster: Effective[]): Placement[] {
  const columns: Effective[][] = []
  const assigned = new Map<string, number>()
  for (const entry of cluster) {
    let index = columns.findIndex((column) => (column[column.length - 1]?.end ?? 0) <= entry.item.start)
    if (index === -1) {
      columns.push([])
      index = columns.length - 1
    }
    columns[index]?.push(entry)
    assigned.set(entry.item.id, index)
  }
  return cluster.map((entry) => {
    const column = assigned.get(entry.item.id) ?? 0
    let span = 1
    while (column + span < columns.length && !overlapsAny(columns[column + span] ?? [], entry)) span += 1
    return { id: entry.item.id, column, columns: columns.length, span }
  })
}

export function packColumns(items: readonly PackItem[], minLength: number): Placement[] {
  const sorted = [...items].sort(comparePackItems).map((item) => ({ item, end: Math.max(item.end, item.start + minLength) }))
  const placements: Placement[] = []
  let cluster: Effective[] = []
  let clusterEnd = Number.NEGATIVE_INFINITY
  for (const entry of sorted) {
    if (cluster.length > 0 && entry.item.start >= clusterEnd) {
      placements.push(...placeCluster(cluster))
      cluster = []
      clusterEnd = Number.NEGATIVE_INFINITY
    }
    cluster.push(entry)
    clusterEnd = Math.max(clusterEnd, entry.end)
  }
  if (cluster.length > 0) placements.push(...placeCluster(cluster))
  return placements
}
