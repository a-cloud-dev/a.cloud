import { useId } from 'react'
import { UsersIcon, XIcon } from 'lucide-react'
import { Avatar } from '../Avatar'
import { IconButton } from '../Button'
import { cn } from '../cn'
import { fill } from '../fill'
import { Select } from '../kit/Select'
import { GroupBadge } from './GroupBadge'
import type { AccessDialogProps, AccessTarget } from './types'

const REMOVE = '/remove'

function Who({ target }: { target: AccessTarget }) {
  return (
    <>
      {target.picture === 'group' ? <GroupBadge /> : <Avatar name={target.name} size={32} />}
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm">{target.name}</p>
        {target.note ? <p className="truncate text-xs text-muted-foreground">{target.note}</p> : null}
      </div>
    </>
  )
}

export function AccessEntries({ labels, roles, entries, owner, onRole, onRemove }: AccessDialogProps) {
  const title = useId()
  const options = [...roles.map((role) => ({ ...role, text: role.label })), { value: REMOVE, label: labels.remove, text: labels.remove }]
  const list = (
    <ul className={cn('p-0', !labels.people && 'mt-2')}>
      {owner ? (
        <li className="flex h-12 items-center gap-3">
          <Who target={owner} />
          <span className="text-sm text-muted-foreground">{labels.owner}</span>
        </li>
      ) : null}
      {entries.map((entry) => (
        <li key={entry.key} className="flex h-12 items-center gap-3">
          <Who target={entry} />
          <Select label={fill(labels.roleOf, { name: entry.name })} value={entry.role} options={options} onChange={(next) => (next === REMOVE ? onRemove(entry.key) : onRole(entry.key, next))} />
        </li>
      ))}
    </ul>
  )
  if (!labels.people) return list
  return (
    <section aria-labelledby={title}>
      <h3 id={title} className="mb-1 text-sm font-semibold">
        {labels.people}
      </h3>
      {list}
    </section>
  )
}

export function AccessEntriesCompact({ labels, roles, entries, owner, state, onRole, onRemove }: AccessDialogProps) {
  const options = roles.map((role) => ({ ...role, text: role.label }))
  return (
    <ul aria-label={labels.people} aria-busy={state === 'loading'} className="flex flex-col border-t border-border pt-1">
      {owner ? (
        <li className="flex h-row items-center gap-2 text-sm text-muted-foreground">
          <Avatar name={owner.name} size={24} />
          <span className="min-w-0 flex-1 truncate">{owner.name}</span>
          <span className="px-2 text-xs">{labels.owner}</span>
        </li>
      ) : null}
      {state === 'loading' ? <li className="flex h-row items-center text-sm text-muted-foreground" role="status">{labels.loading}</li> : null}
      {state === 'ready' && entries.length === 0 ? <li className="flex h-row items-center text-sm text-muted-foreground">{labels.empty}</li> : null}
      {entries.map((entry) => (
        <li key={entry.key} className="flex h-row items-center gap-2">
          {entry.picture === 'group' ? <span className="flex size-6 items-center justify-center text-muted-foreground"><UsersIcon className="size-4" aria-hidden /></span> : <Avatar name={entry.name} size={24} />}
          <span className="min-w-0 flex-1 truncate text-sm">{entry.name}</span>
          <Select label={fill(labels.roleOf, { name: entry.name })} value={entry.role} options={options} onChange={(next) => onRole(entry.key, next)} />
          <IconButton small icon={XIcon} label={fill(labels.remove, { name: entry.name })} onClick={() => onRemove(entry.key)} />
        </li>
      ))}
    </ul>
  )
}
