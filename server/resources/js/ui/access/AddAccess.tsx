import { UserPlusIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Avatar } from '../Avatar'
import { TextField } from '../Fields'
import { Icon } from '../Icon'
import { RowButton } from '../kit/RowButton'
import { Select } from '../kit/Select'
import { GroupBadge } from './GroupBadge'
import type { AccessDialogProps, AccessTarget } from './types'

type Props = Pick<AccessDialogProps, 'roles' | 'query' | 'matches' | 'newRole' | 'onQuery' | 'onNewRole' | 'onAdd'> & { disabled?: boolean; autoFocus?: boolean }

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
      {target.picture === 'group' ? <GroupBadge /> : <Avatar name={target.name} size={32} src={target.src} />}
      <span className="min-w-0 flex-1">
        <span className="block truncate text-sm">{target.name}</span>
        {target.note ? <span className="block truncate text-xs text-muted-foreground">{target.note}</span> : null}
      </span>
    </RowButton>
  )
}

export function AddAccess({ roles, query, matches, newRole, onQuery, onNewRole, onAdd, disabled, autoFocus }: Props) {
  const t = useT()
  const searching = query.trim() !== ''
  return (
    <div data-slot="add-access">
      <div className="flex items-end gap-2">
        <TextField
          label={t('share.addPeople')}
          value={query}
          autoComplete="off"
          className="min-w-0 [&>label]:whitespace-nowrap"
          autoFocus={autoFocus}
          disabled={disabled}
          role="combobox"
          aria-expanded={searching && matches !== null}
          onChange={(event) => onQuery(event.target.value)}
          trailing={<Icon icon={UserPlusIcon} size={20} />}
        />
        {searching && newRole !== undefined ? <Select label={t('share.role')} value={newRole} options={roles.map((role) => ({ ...role, text: role.label }))} onChange={(role) => onNewRole?.(role)} field /> : null}
      </div>
      {searching && matches ? (
        matches.length === 0 ? (
          <p className="px-2 py-3 text-sm text-muted-foreground">{t('share.noMatches')}</p>
        ) : (
          <ul role="listbox" aria-label={t('share.suggestions')} className="scroll-thin max-h-56 overflow-y-auto p-0">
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
