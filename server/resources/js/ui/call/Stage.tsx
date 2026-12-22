import { useRef } from 'react'
import { UserPlusIcon } from 'lucide-react'
import { Button } from '../Button'
import type { LiveReaction, LiveTile } from '../hooks/liveSnapshot'
import { useElementSize } from '../hooks/useElementSize'
import { useIsPhone } from '../hooks/useMediaQuery'
import { Icon } from '../Icon'
import { ACTION_ICONS } from './actionIcons'
import { actionsAt } from './actions'
import { featuredTile, gridShape, otherTiles, shownTiles } from './layout'
import { VideoTrack } from './MediaTrack'
import { fill } from './text'
import { LABEL, Tile } from './Tile'
import type { CallAction, CallLabels, CallLayout } from './types'

const GAP = 8
const MOST = { phone: 6, wide: 16 }

type Props = {
  tiles: LiveTile[]
  labels: CallLabels
  layout: CallLayout
  pinned: string | null
  reactions: readonly LiveReaction[]
  actions: readonly CallAction[]
  onPin: (identity: string) => void
  onPeople: (() => void) | null
}

type TilesProps = Pick<Props, 'tiles' | 'labels' | 'pinned' | 'onPin'>

function Reactions({ reactions }: { reactions: readonly LiveReaction[] }) {
  return (
    <div aria-live="polite" className="pointer-events-none absolute bottom-4 left-1/2 z-10 flex -translate-x-1/2 flex-col items-center gap-1.5">
      {reactions.slice(-5).map((reaction) => (
        <div key={reaction.id} className="inline-flex animate-in items-center gap-2 rounded-md bg-popover px-2.5 py-1.5 text-sm text-popover-foreground shadow-md">
          <span className="text-xl">{reaction.emoji}</span>
          <span className="max-w-36 truncate font-medium">{reaction.name}</span>
        </div>
      ))}
    </div>
  )
}

function Alone({ labels, actions }: Pick<Props, 'labels' | 'actions'>) {
  return (
    <div role="status" className="absolute top-4 left-1/2 z-10 flex w-11/12 max-w-md -translate-x-1/2 items-center gap-3 rounded-lg bg-popover p-3 text-popover-foreground shadow-md">
      <span className="grid size-9 shrink-0 place-items-center rounded-md bg-selected text-selected-foreground">
        <Icon icon={UserPlusIcon} size={18} />
      </span>
      <div className="min-w-0 flex-1">
        <p className="text-sm font-semibold">{labels.alone}</p>
        <p className="text-xs text-muted-foreground">{labels.aloneHint}</p>
      </div>
      {actionsAt(actions, 'alone').map((action) => (
        <Button key={action.id} variant="filled" compact icon={ACTION_ICONS[action.icon]} onClick={action.onRun}>
          {action.label}
        </Button>
      ))}
    </div>
  )
}

function Strip({ tiles, labels, pinned, onPin }: TilesProps) {
  return (
    <div className="flex w-52 shrink-0 flex-col gap-2 overflow-y-auto p-px max-md:w-auto max-md:flex-row max-md:overflow-x-auto">
      {tiles.map((tile) => (
        <Tile key={tile.identity} tile={tile} labels={labels} compact pinned={tile.identity === pinned} onPin={() => onPin(tile.identity)} className="aspect-video flex-none max-md:w-36" />
      ))}
    </div>
  )
}

function Grid({ tiles, labels, pinned, onPin, onPeople }: TilesProps & Pick<Props, 'onPeople'>) {
  const box = useRef<HTMLDivElement>(null)
  const phone = useIsPhone()
  const { shown, hidden } = shownTiles(tiles, phone ? MOST.phone : MOST.wide)
  const { width, height } = gridShape(shown.length + (hidden > 0 ? 1 : 0), useElementSize(box), GAP)
  return (
    <div ref={box} className="flex min-h-0 min-w-0 flex-1 flex-wrap content-center items-center justify-center gap-2 overflow-hidden">
      {shown.map((tile) => (
        <div key={tile.identity} className="grid" style={{ width, height }}>
          <Tile tile={tile} labels={labels} compact={height < 200} pinned={tile.identity === pinned} onPin={() => onPin(tile.identity)} />
        </div>
      ))}
      {hidden > 0 ? (
        <div className="grid" style={{ width, height }}>
          <Button variant="tonal" className="h-full" onClick={() => onPeople?.()}>
            {fill(labels.others, { n: String(hidden) })}
          </Button>
        </div>
      ) : null}
    </div>
  )
}

function Main({ tiles, labels, layout, pinned, onPin, onPeople }: Omit<Props, 'reactions' | 'actions'>) {
  const presenter = tiles.find((tile) => tile.screen !== null && !tile.isLocal)
  if (presenter?.screen) {
    const text = fill(labels.presenting, { name: presenter.name })
    return (
      <>
        <div className="relative min-h-0 min-w-0 flex-1 overflow-hidden rounded-lg bg-black ring-1 ring-border">
          <VideoTrack track={presenter.screen} contain label={text} />
          <span className={LABEL}>{text}</span>
        </div>
        <Strip tiles={tiles} labels={labels} pinned={pinned} onPin={onPin} />
      </>
    )
  }
  const local = tiles.find((tile) => tile.isLocal)
  const isPinned = tiles.some((tile) => tile.identity === pinned)
  const featured = featuredTile(tiles, pinned)
  if (featured && tiles.length > 1 && (isPinned || layout === 'speaker')) {
    return (
      <>
        <Tile tile={featured} labels={labels} pinned={featured.identity === pinned} onPin={() => onPin(featured.identity)} className="flex-1" />
        <Strip tiles={otherTiles(tiles, featured)} labels={labels} pinned={pinned} onPin={onPin} />
      </>
    )
  }
  if (tiles.length === 2 && featured && local && featured !== local) {
    return (
      <div className="relative flex min-h-0 min-w-0 flex-1">
        <Tile tile={featured} labels={labels} onPin={() => onPin(featured.identity)} className="flex-1" />
        <Tile tile={local} labels={labels} compact onPin={() => onPin(local.identity)} className="absolute right-3 bottom-3 z-10 aspect-video w-56 shadow-lg max-sm:w-32" />
      </div>
    )
  }
  if (tiles.length === 1 && local) return <Tile tile={local} labels={labels} className="flex-1" />
  return <Grid tiles={tiles} labels={labels} pinned={pinned} onPin={onPin} onPeople={onPeople} />
}

export function Stage({ reactions, actions, ...main }: Props) {
  return (
    <div className="relative flex min-h-0 min-w-0 flex-1 gap-2 max-md:flex-col">
      <Main {...main} />
      {main.tiles.length === 1 ? <Alone labels={main.labels} actions={actions} /> : null}
      <Reactions reactions={reactions} />
    </div>
  )
}
