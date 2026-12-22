import { useState } from 'react'
import { HandIcon, MicIcon, MicOffIcon, PinIcon, PinOffIcon, VideoIcon, VideoOffIcon } from 'lucide-react'
import { Avatar } from '../Avatar'
import { IconButton } from '../Button'
import { cn } from '../cn'
import type { LiveTile } from '../hooks/liveSnapshot'
import { Icon } from '../Icon'
import { SearchField } from '../kit/SearchField'
import { peopleOrder } from './layout'
import { SidePanel } from './SidePanel'
import { fill, peopleText } from './text'
import type { CallLabels } from './types'

const SEARCH_FROM = 8

type Props = { tiles: LiveTile[]; labels: CallLabels; pinned: string | null; onPin: (identity: string) => void; onClose: () => void }

export function PeoplePanel({ tiles, labels, pinned, onPin, onClose }: Props) {
  const [term, setTerm] = useState('')
  const wanted = term.trim().toLocaleLowerCase()
  const people = peopleOrder(tiles).filter((tile) => tile.name.toLocaleLowerCase().includes(wanted))
  return (
    <SidePanel label={labels.people} title={labels.people} closeLabel={labels.close} onClose={onClose}>
      {tiles.length >= SEARCH_FROM ? (
        <div className="px-3 pt-3">
          <SearchField label={labels.searchPeople} placeholder={labels.searchPeople} value={term} onChange={setTerm} />
        </div>
      ) : null}
      <p className="px-4 pt-3 pb-1 text-xs font-medium text-muted-foreground">{peopleText(labels, tiles.length)}</p>
      <ul className="m-0 min-h-0 list-none flex-1 overflow-y-auto px-2 pb-3">
        {people.map((tile) => {
          const isPinned = tile.identity === pinned
          const speaking = tile.speaking && tile.micOn
          return (
            <li key={tile.identity} className="group flex min-h-11 items-center gap-2.5 rounded-md px-2 hover:bg-accent">
              <span className={cn('inline-flex rounded-full', speaking && 'ring-2 ring-primary')}>
                <Avatar name={tile.name} size={32} />
              </span>
              <span className="min-w-0 flex-1 truncate text-base">{tile.isLocal ? fill(labels.youName, { name: tile.name }) : tile.name}</span>
              {tile.handRaised ? <Icon icon={HandIcon} size={16} className="text-signal-amber" /> : null}
              <span className={cn('inline-flex', !isPinned && 'opacity-0 group-hover:opacity-100 focus-within:opacity-100 pointer-coarse:opacity-100')}>
                <IconButton icon={isPinned ? PinOffIcon : PinIcon} label={isPinned ? labels.unpin : labels.pin} small onClick={() => onPin(tile.identity)} />
              </span>
              <Icon icon={tile.camOn ? VideoIcon : VideoOffIcon} size={16} className={tile.camOn ? 'text-muted-foreground' : 'text-subtle'} />
              <span role="img" aria-label={tile.micOn ? labels.devices.microphone : labels.muted} className={cn('inline-flex', speaking ? 'text-primary' : tile.micOn ? 'text-muted-foreground' : 'text-destructive')}>
                <Icon icon={tile.micOn ? MicIcon : MicOffIcon} size={16} />
              </span>
            </li>
          )
        })}
      </ul>
    </SidePanel>
  )
}
