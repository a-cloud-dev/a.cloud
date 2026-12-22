import type { LiveReaction, LiveTile } from '../hooks/liveSnapshot'
import { VideoTrack } from './MediaTrack'
import { useIsPhone } from '../hooks/useMediaQuery'
import { featuredTile, otherTiles } from './layout'
import { LABEL, Tile } from './Tile'
import { fill } from './text'
import type { CallLabels, CallLayout } from './types'

export function columnsFor(count: number): number {
  if (count <= 2) return Math.max(count, 1)
  if (count <= 4) return 2
  if (count <= 9) return 3
  return 4
}

type Props = {
  tiles: LiveTile[]
  labels: CallLabels
  layout: CallLayout
  pinned: string | null
  onPin: (identity: string) => void
  reactions: readonly LiveReaction[]
}

function ReactionOverlay({ reactions }: { reactions: readonly LiveReaction[] }) {
  if (reactions.length === 0) return null
  return (
    <div aria-live="polite" className="pointer-events-none absolute bottom-4 left-4 z-10 flex flex-col gap-1.5">
      {reactions.slice(-5).map((reaction) => (
        <div
          key={reaction.id}
          className="inline-flex items-center gap-2 self-start rounded-full bg-popover/90 px-3 py-1.5 text-sm text-popover-foreground shadow-md backdrop-blur-sm"
        >
          <span className="text-base leading-none">{reaction.emoji}</span>
          <span className="max-w-36 truncate text-xs font-medium">{reaction.name}</span>
        </div>
      ))}
    </div>
  )
}

export function Stage({ tiles, labels, layout, pinned, onPin, reactions }: Props) {
  const phone = useIsPhone()
  const presenter = tiles.find((tile) => tile.screen !== null)
  const pinOf = (identity: string) => () => onPin(identity)
  if (presenter?.screen) {
    const name = presenter.isLocal ? labels.you : presenter.name
    return (
      <div className="relative flex min-h-0 min-w-0 flex-1 gap-3 max-md:flex-col">
        <div className="relative min-w-0 flex-1 overflow-hidden rounded-lg bg-sidebar ring-1 ring-border">
          <VideoTrack track={presenter.screen} contain label={fill(labels.presenting, { name })} />
          <span className={LABEL}>{fill(labels.presenting, { name })}</span>
        </div>
        <div className="flex w-56 flex-col gap-2.5 overflow-y-auto max-md:w-auto max-md:flex-row">
          {tiles.map((tile) => (
            <Tile labels={labels} key={tile.identity} tile={tile} compact pinned={tile.identity === pinned} onPin={pinOf(tile.identity)} className="aspect-video flex-none max-md:w-40" />
          ))}
        </div>
        <ReactionOverlay reactions={reactions} />
      </div>
    )
  }
  const pinnedTile = pinned ? tiles.find((tile) => tile.identity === pinned) : undefined
  if ((pinnedTile || layout === 'speaker') && tiles.length > 1) {
    const featured = featuredTile(tiles, pinned)
    return (
      <div className="relative flex min-h-0 min-w-0 flex-1 gap-3 max-md:flex-col">
        {featured ? <Tile labels={labels} key={featured.identity} tile={featured} pinned={featured.identity === pinned} onPin={pinOf(featured.identity)} className="flex-1" /> : null}
        <div className="flex w-56 flex-col gap-2.5 overflow-y-auto max-md:w-auto max-md:flex-row">
          {otherTiles(tiles, featured).map((tile) => (
            <Tile labels={labels} key={tile.identity} tile={tile} compact pinned={tile.identity === pinned} onPin={pinOf(tile.identity)} className="aspect-video flex-none max-md:w-40" />
          ))}
        </div>
        <ReactionOverlay reactions={reactions} />
      </div>
    )
  }
  const remote = tiles.filter((tile) => !tile.isLocal)
  const local = tiles.find((tile) => tile.isLocal)
  if (layout === 'grid' && tiles.length === 2 && remote.length === 1 && local) {
    const peer = remote[0]
    if (peer) {
      return (
        <div className="relative flex min-h-0 min-w-0 flex-1">
          <Tile labels={labels} tile={peer} pinned={peer.identity === pinned} onPin={pinOf(peer.identity)} className="flex-1" />
          <div className="absolute right-4 bottom-4 z-10 aspect-video w-52 max-sm:right-2.5 max-sm:bottom-2.5 max-sm:w-32">
            <Tile labels={labels} tile={local} compact pinned={local.identity === pinned} onPin={pinOf(local.identity)} className="size-full shadow-lg ring-1 ring-border" />
          </div>
          <ReactionOverlay reactions={reactions} />
        </div>
      )
    }
  }
  const columns = Math.min(columnsFor(tiles.length), phone ? 2 : 4)
  return (
    <div className="relative grid min-h-0 min-w-0 flex-1 auto-rows-fr gap-3" style={{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` }}>
      {tiles.map((tile) => (
        <Tile labels={labels} key={tile.identity} tile={tile} pinned={tile.identity === pinned} onPin={pinOf(tile.identity)} />
      ))}
      <ReactionOverlay reactions={reactions} />
    </div>
  )
}
