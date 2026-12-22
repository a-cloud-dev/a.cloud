import { HandIcon, MicIcon, MicOffIcon, PinIcon, PinOffIcon, Volume2Icon } from 'lucide-react'
import { Avatar } from '../Avatar'
import { IconButton } from '../Button'
import { Icon } from '../Icon'
import type { LiveTile } from '../hooks/liveSnapshot'
import { SidePanel } from './SidePanel'
import { fill, peopleText } from './text'
import type { CallLabels } from './types'

type Props = { tiles: LiveTile[]; labels: CallLabels; pinned: string | null; onPin: (identity: string) => void; onClose: () => void }

export function PeoplePanel({ tiles, labels, pinned, onPin, onClose }: Props) {
  return (
    <SidePanel label={labels.people} title={peopleText(labels, tiles.length)} strong closeLabel={labels.close} onClose={onClose}>
      <ul className="overflow-y-auto px-2 pb-3">
        {tiles.map((tile) => {
          const isPinned = tile.identity === pinned
          const speaking = tile.speaking && tile.micOn
          return (
            <li key={tile.identity} className="flex items-center gap-2.5 rounded-md p-2 hover:bg-accent/60">
              <span className={speaking ? 'inline-flex rounded-full ring-2 ring-primary' : 'inline-flex'}>
                <Avatar name={tile.name} id={tile.identity.length} size={34} />
              </span>
              <span className="min-w-0 flex-1 truncate text-sm">{tile.isLocal ? fill(labels.youName, { name: tile.name }) : tile.name}</span>
              {tile.handRaised ? <Icon icon={HandIcon} size={18} className="text-primary" /> : null}
              <IconButton icon={isPinned ? PinOffIcon : PinIcon} label={isPinned ? labels.unpin : labels.pin} small onClick={() => onPin(tile.identity)} />
              <Icon
                icon={!tile.micOn ? MicOffIcon : speaking ? Volume2Icon : MicIcon}
                size={18}
                className={!tile.micOn ? 'text-destructive' : speaking ? 'text-primary' : 'text-muted-foreground'}
              />
            </li>
          )
        })}
      </ul>
    </SidePanel>
  )
}
