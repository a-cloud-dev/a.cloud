import { HandIcon, MicOffIcon, PinIcon, PinOffIcon, WifiLowIcon } from 'lucide-react'
import { Avatar } from '../Avatar'
import { IconButton } from '../Button'
import { cn } from '../cn'
import type { LiveTile } from '../hooks/liveSnapshot'
import { Icon } from '../Icon'
import { VideoTrack } from './MediaTrack'
import { fill } from './text'
import type { CallLabels } from './types'

export const LABEL = 'absolute bottom-2 left-2 flex h-6 max-w-5/6 items-center gap-1.5 rounded-sm bg-popover/90 px-2 text-xs font-medium text-popover-foreground'

type Props = { tile: LiveTile; labels: CallLabels; className?: string; pinned?: boolean; compact?: boolean; onPin?: () => void }

export function Tile({ tile, labels, className, pinned = false, compact = false, onPin }: Props) {
  const name = tile.isLocal ? fill(labels.youName, { name: tile.name }) : tile.name
  const active = tile.speaking && tile.micOn
  return (
    <div data-speaking={active} className={cn('group relative grid min-h-0 min-w-0 place-items-center overflow-hidden rounded-lg bg-muted ring-1 ring-border', className)}>
      <Avatar name={tile.name} size={compact ? 48 : 88} />
      {tile.camOn && tile.camera ? (
        <div className="absolute inset-0">
          <VideoTrack track={tile.camera} mirror={tile.isLocal} label={name} />
        </div>
      ) : null}
      <span aria-hidden className={cn('pointer-events-none absolute inset-0 rounded-lg ring-inset transition-shadow duration-150', active ? 'ring-3 ring-primary' : tile.handRaised ? 'ring-2 ring-signal-amber' : 'ring-0')} />
      {onPin ? (
        <span data-pinned={pinned} className="absolute top-2 right-2 rounded-md bg-popover/90 text-popover-foreground opacity-0 transition-opacity group-hover:opacity-100 focus-within:opacity-100 data-[pinned=true]:opacity-100">
          <IconButton icon={pinned ? PinOffIcon : PinIcon} label={pinned ? labels.unpin : labels.pin} small onClick={onPin} />
        </span>
      ) : null}
      <span className={LABEL}>
        {tile.handRaised ? (
          <span role="img" aria-label={labels.handRaised} className="inline-flex text-signal-amber">
            <Icon icon={HandIcon} size={14} />
          </span>
        ) : null}
        <span className="truncate">{name}</span>
        {tile.micOn ? null : (
          <span role="img" aria-label={labels.muted} className="inline-flex text-muted-foreground">
            <Icon icon={MicOffIcon} size={14} />
          </span>
        )}
        {tile.weak ? (
          <span role="img" aria-label={labels.weak} className="inline-flex text-signal-red">
            <Icon icon={WifiLowIcon} size={14} />
          </span>
        ) : null}
      </span>
    </div>
  )
}
