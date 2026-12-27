import { useId } from 'react'
import { XIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Avatar } from '../Avatar'
import { IconButton } from '../Button'
import { Select } from '../kit/Select'
import { GroupBadge } from './GroupBadge'
import type { AccessRole, AccessTarget } from './types'

type Props = {
  heading?: string
  roles: readonly AccessRole[]
  entries: readonly (AccessTarget & { role?: string })[]
  owner?: AccessTarget
  others?: number
  empty?: string
  disabled?: boolean
  onRole?: (key: string, role: string) => void
  onRemove?: (key: string) => void
}

const REMOVE = '/remove'

function Who({ target }: { target: AccessTarget }) {
  return (
    <>
      {target.picture === 'group' ? <GroupBadge /> : <Avatar name={target.name} size={32} src={target.src} />}
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm">{target.name}</p>
        {target.note ? <p className="truncate text-xs text-muted-foreground">{target.note}</p> : null}
      </div>
    </>
  )
}

export function AccessEntries({ heading, roles, entries, owner, others = 0, empty, disabled, onRole, onRemove }: Props) {
  const t = useT()
  const headingId = useId()
  const options = [...roles.map((role) => ({ ...role, text: role.label })), ...(onRemove ? [{ value: REMOVE, label: t('share.remove'), text: t('share.remove') }] : [])]
  return (
    <section aria-labelledby={headingId}>
      <h3 id={headingId} className="mb-1 text-sm font-semibold">
        {heading ?? t('share.peopleWithAccess')}
      </h3>
      <ul className="p-0">
        {owner ? (
          <li className="flex h-12 items-center gap-3">
            <Who target={owner} />
            <span className="text-sm text-muted-foreground">{t('share.owner')}</span>
          </li>
        ) : null}
        {entries.map((entry) => (
          <li key={entry.key} className="flex h-12 items-center gap-3">
            <Who target={entry} />
            {entry.role !== undefined && onRole ? (
              <Select label={t('share.roleFor', { name: entry.name })} value={entry.role} options={options} disabled={disabled} onChange={(next) => (next === REMOVE ? onRemove?.(entry.key) : onRole(entry.key, next))} />
            ) : (
              <>
                {entry.role === undefined ? null : <span className="text-sm text-muted-foreground">{roles.find((role) => role.value === entry.role)?.label ?? entry.role}</span>}
                {onRemove ? <IconButton small icon={XIcon} label={t('share.removeFor', { name: entry.name })} disabled={disabled} onClick={() => onRemove(entry.key)} /> : null}
              </>
            )}
          </li>
        ))}
      </ul>
      {others > 0 ? <p className="py-2 text-sm text-muted-foreground">{t.plural('share.others', others)}</p> : null}
      {empty && entries.length === 0 ? <p className="py-2 text-sm text-muted-foreground">{empty}</p> : null}
    </section>
  )
}
