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
