import { UserPlusIcon, UsersIcon } from 'lucide-react'
import { Avatar } from '../Avatar'
import { Button } from '../Button'
import { TextField } from '../Fields'
import { Icon } from '../Icon'
import { InlineInput } from '../kit/InlineInput'
import { RowButton } from '../kit/RowButton'
import { Select } from '../kit/Select'
import { Menu } from '../Menu'
import { cn } from '../cn'
import { GroupBadge } from './GroupBadge'
import type { AccessDialogProps, AccessTarget } from './types'

function Match({ target, onAdd }: { target: AccessTarget; onAdd: (key: string) => void }) {
  if (target.picture === 'none') {
    return (
      <RowButton className="h-10 px-2" onClick={() => onAdd(target.key)}>
        <span className="truncate text-sm">{target.name}</span>
      </RowButton>
    )
  }
  return (
    <RowButton className="h-12 gap-3 px-2" onClick={() => onAdd(target.key)}>
      {target.picture === 'group' ? <GroupBadge /> : <Avatar name={target.name} size={32} />}
      <span className="min-w-0 flex-1">
        <span className="block truncate text-sm">{target.name}</span>
        {target.note ? <span className="block truncate text-xs text-muted-foreground">{target.note}</span> : null}
      </span>
    </RowButton>
  )
}

export function AddAccess({ labels, roles, query, matches, newRole, onQuery, onNewRole, onAdd }: AccessDialogProps) {
  const searching = query.trim() !== ''
  return (
    <div>
      <div className={cn('flex items-end gap-2', !labels.people && 'mt-1')}>
        <TextField
          label={labels.add}
          value={query}
          autoComplete="off"
          role="combobox"
          aria-expanded={searching && matches !== null}
          onChange={(event) => onQuery(event.target.value)}
          trailing={labels.people ? <Icon icon={UserPlusIcon} size={20} /> : undefined}
        />
        {searching && newRole !== undefined ? <Select label={labels.role} value={newRole} options={roles.map((role) => ({ ...role, text: role.label }))} onChange={(role) => onNewRole?.(role)} field /> : null}
      </div>
      {searching && matches ? (
        matches.length === 0 ? (
          <p className={cn('py-3 text-sm text-muted-foreground', labels.people && 'px-2')}>{labels.noMatches}</p>
        ) : (
          <ul role="listbox" aria-label={labels.suggestions ?? labels.add} className={cn('scroll-thin overflow-y-auto p-0', labels.people ? 'max-h-56' : 'max-h-52')}>
            {matches.map((target) => (
              <li key={target.key} role="option" aria-selected={false}>
                <Match target={target} onAdd={onAdd} />
              </li>
            ))}
          </ul>
        )
      ) : null}
    </div>
  )
}

export function AddAccessCompact({ labels, query, matches, groups = [], onQuery, onAdd }: AccessDialogProps) {
  return (
    <>
      <div className="flex flex-col gap-1">
        <div className="[&_input]:h-7">
          <InlineInput label={labels.add} placeholder={labels.add} width="100%" value={query} onChange={(event) => onQuery(event.target.value)} />
        </div>
        <ul aria-label={labels.suggestions ?? labels.add} className={cn('flex flex-col', query.trim() !== '' && 'pt-1 pb-2')}>
          {(query.trim() === '' ? [] : (matches ?? [])).map((target) => (
            <li key={target.key}>
              <RowButton className="h-row rounded-md px-2" onClick={() => onAdd(target.key)}>
                <Avatar name={target.name} size={24} />
                <span className="min-w-0 flex-1 truncate">{target.name}</span>
                <span className="truncate text-xs text-subtle">{target.note}</span>
              </RowButton>
            </li>
          ))}
        </ul>
      </div>
      {labels.addGroup ? (
        <div>{groups.length > 0 ? <Menu trigger={<Button variant="outlined" icon={UsersIcon}>{labels.addGroup}</Button>} entries={groups.map((group) => ({ id: group.key, label: group.name, onSelect: () => onAdd(group.key) }))} /> : null}</div>
      ) : null}
    </>
  )
}
