import type { CollabParticipant } from '@/types/api'
import { Avatar } from './Avatar'
import { cn } from './cn'
import { Popover, PopoverContent, PopoverTrigger } from './shadcn/popover'
import { Tooltip, TooltipContent, TooltipTrigger } from './shadcn/tooltip'

const VISIBLE = 4
const SIZE = 24

export type PresenceLabels = {
  group: string
  you: string
  viewing: string
  editing: string
  none: string
}

type Props = {
  participants: readonly CollabParticipant[]
  youConnection: string | null
  labels: PresenceLabels
  compact?: boolean
}

function Ring({ person, mine, labels }: { person: CollabParticipant; mine: boolean; labels: PresenceLabels }) {
  const label = mine ? `${person.name} (${labels.you})` : person.name
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span data-slot="presence-avatar" className="inline-flex rounded-full border-2 bg-background" style={{ borderColor: person.color }}>
          <Avatar name={person.name} src={person.avatar} size={SIZE} label={label} />
        </span>
      </TooltipTrigger>
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  )
}

function Row({ person, mine, labels }: { person: CollabParticipant; mine: boolean; labels: PresenceLabels }) {
  return (
    <li className="flex h-9 items-center gap-2 text-sm">
      <Ring person={person} mine={mine} labels={labels} />
      <span className="min-w-0 flex-1 truncate">{person.name}</span>
      <span className="text-xs text-muted-foreground">{person.permission === 'edit' ? labels.editing : labels.viewing}</span>
    </li>
  )
}

export function PresenceStack({ participants, youConnection, labels, compact = false }: Props) {
  if (participants.length === 0) return null
  const ordered = [...participants].sort((a, b) => Number(b.connection === youConnection) - Number(a.connection === youConnection))
  const shown = compact ? [] : ordered.slice(0, VISIBLE)
  const rest = ordered.length - shown.length
  return (
    <div data-slot="presence-stack" role="group" aria-label={labels.group} className="flex items-center -space-x-1">
      {shown.map((person) => (
        <Ring key={person.connection} person={person} mine={person.connection === youConnection} labels={labels} />
      ))}
      <Popover>
        <PopoverTrigger asChild>
          <button
            type="button"
            aria-label={labels.group}
            className={cn('inline-flex h-control min-w-control cursor-pointer items-center justify-center rounded-sm px-1 text-xs text-muted-foreground outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40', !compact && 'ml-2 h-6 min-w-6')}
          >
            {!compact && rest > 0 ? `+${rest}` : ordered.length}
          </button>
        </PopoverTrigger>
        <PopoverContent align="end" className="w-64">
          <ul className="grid divide-y divide-border">
            {ordered.length === 0 ? <li className="h-9 text-sm text-muted-foreground">{labels.none}</li> : null}
            {ordered.map((person) => (
              <Row key={person.connection} person={person} mine={person.connection === youConnection} labels={labels} />
            ))}
          </ul>
        </PopoverContent>
      </Popover>
    </div>
  )
}
