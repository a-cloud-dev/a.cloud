import type { LiveTile } from '../hooks/liveSnapshot'
import type { CallLayout } from './types'

export function featuredTile(tiles: readonly LiveTile[], pinnedId?: string | null): LiveTile | undefined {
  if (pinnedId) {
    const pinned = tiles.find((tile) => tile.identity === pinnedId)
    if (pinned) return pinned
  }
  const remote = tiles.filter((tile) => !tile.isLocal)
  return tiles.find((tile) => tile.screen !== null) ?? remote.find((tile) => tile.speaking && tile.micOn) ?? remote[0] ?? tiles[0]
}

export function otherTiles(tiles: readonly LiveTile[], featured: LiveTile | undefined): LiveTile[] {
  return tiles.filter((tile) => tile.identity !== featured?.identity)
}

export function nextLayout(layout: CallLayout): CallLayout {
  return layout === 'grid' ? 'speaker' : 'grid'
}

export type GridShape = { columns: number; width: number; height: number }

const RATIO = 16 / 9
const TALLEST = 3 / 4

export function gridShape(count: number, area: { width: number; height: number }, gap: number): GridShape {
  const best = { columns: 1, width: 0, height: 0 }
  for (let columns = 1; columns <= Math.max(count, 1); columns += 1) {
    const rows = Math.ceil(count / columns)
    const cellWidth = Math.max(0, (area.width - gap * (columns - 1)) / columns)
    const cellHeight = Math.max(0, (area.height - gap * (rows - 1)) / rows)
    const width = Math.min(cellWidth, cellHeight * RATIO)
    const height = Math.min(cellHeight, width / TALLEST)
    if (width * height > best.width * best.height) Object.assign(best, { columns, width, height })
  }
  return { columns: best.columns, width: Math.floor(best.width), height: Math.floor(best.height) }
}

export function shownTiles(tiles: readonly LiveTile[], limit: number): { shown: LiveTile[]; hidden: number } {
  if (tiles.length <= limit) return { shown: [...tiles], hidden: 0 }
  const weight = (tile: LiveTile) => (tile.isLocal ? 0 : tile.handRaised ? 1 : tile.speaking ? 2 : tile.camOn ? 3 : 4)
  const kept = new Set([...tiles].sort((a, b) => weight(a) - weight(b)).slice(0, limit - 1).map((tile) => tile.identity))
  return { shown: tiles.filter((tile) => kept.has(tile.identity)), hidden: tiles.length - limit + 1 }
}

export function peopleOrder(tiles: readonly LiveTile[]): LiveTile[] {
  const weight = (tile: LiveTile) => (tile.handRaised ? 0 : tile.isLocal ? 1 : 2)
  return [...tiles].sort((a, b) => weight(a) - weight(b) || a.name.localeCompare(b.name))
}
