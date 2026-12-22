import { Avatar } from '../Avatar'
import { IconButton } from '../Button'
import { Icon } from '../Icon'
import { VideoTrack } from './MediaTrack'
import type { LiveTile } from '../hooks/liveSnapshot'
import { cn } from '../cn'
import { fill } from './text'
import type { CallLabels } from './types'
import { HandIcon, MicOffIcon, PinIcon, PinOffIcon, Volume2Icon } from 'lucide-react'

export const LABEL = 'absolute bottom-2.5 left-2.5 flex max-w-5/6 items-center gap-1.5 rounded-full bg-popover/85 px-2.5 py-1 text-xs font-medium text-popover-foreground shadow-xs backdrop-blur-sm'

type Props = {
  tile: LiveTile
  labels: CallLabels
  className?: string
  pinned?: boolean
  compact?: boolean
  onPin?: () => void
}

export function Tile({ tile, labels, className, pinned = false, compact = false, onPin }: Props) {
  const name = tile.isLocal ? fill(labels.youName, { name: tile.name }) : tile.name
  const active = tile.speaking && tile.micOn
  return (
    <div
      className={cn(
        'group relative grid min-h-0 min-w-0 place-items-center overflow-hidden rounded-lg bg-sidebar ring-2 ring-transparent transition-all duration-150 data-[speaking=true]:ring-primary',
        className,
      )}
      data-speaking={active}
    >
      {tile.camOn && tile.camera ? (
        <VideoTrack track={tile.camera} mirror={tile.isLocal} label={name} />
      ) : (
        <span
          className={cn(
            'inline-flex rounded-full p-1 transition-all duration-150',
            active ? 'ring-4 ring-primary/40' : 'ring-0',
          )}
        >
          <Avatar name={tile.name} id={tile.identity.length} size={compact ? 52 : 96} />
        </span>
      )}
      <div className="absolute top-2.5 left-2.5 flex items-center gap-1.5">
        {tile.handRaised ? (
          <span
            className="grid size-8 place-items-center rounded-full bg-primary text-primary-foreground shadow-sm"
            role="img"
            aria-label={labels.handRaised}
          >
            <Icon icon={HandIcon} size={18} />
          </span>
        ) : null}
        {pinned ? (
          <span
            className="grid size-7 place-items-center rounded-full bg-popover/85 text-popover-foreground shadow-xs backdrop-blur-sm"
            role="img"
            aria-label={labels.pinned}
          >
            <Icon icon={PinIcon} size={14} />
          </span>
        ) : null}
      </div>
      {onPin ? (
        <span
          data-pinned={pinned}
          className="absolute top-2 right-2 rounded-full bg-popover/80 opacity-0 shadow-xs backdrop-blur-sm transition-opacity group-hover:opacity-100 focus-within:opacity-100 data-[pinned=true]:opacity-100"
        >
          <IconButton icon={pinned ? PinOffIcon : PinIcon} label={pinned ? labels.unpin : labels.pin} small onClick={onPin} />
        </span>
      ) : null}
      <span className={LABEL}>
        {!tile.micOn ? (
          <Icon icon={MicOffIcon} size={14} className="shrink-0 text-destructive" />
        ) : active ? (
          <Icon icon={Volume2Icon} size={14} className="shrink-0 text-primary" />
        ) : null}
        <span className="truncate">{name}</span>
      </span>
    </div>
  )
}
