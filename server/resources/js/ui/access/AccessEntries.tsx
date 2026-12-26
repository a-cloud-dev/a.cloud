import { useId } from 'react'
import { useT } from '@/i18n'
import { Avatar } from '../Avatar'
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

export function AccessEntries({ roles, entries, owner, onRole, onRemove }: AccessDialogProps) {
  const t = useT()
  const title = useId()
  const options = [...roles.map((role) => ({ ...role, text: role.label })), { value: REMOVE, label: t('share.remove'), text: t('share.remove') }]
  return (
    <section aria-labelledby={title}>
      <h3 id={title} className="mb-1 text-sm font-semibold">
        {t('share.peopleWithAccess')}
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
            <Select label={t('share.roleFor', { name: entry.name })} value={entry.role} options={options} onChange={(next) => (next === REMOVE ? onRemove(entry.key) : onRole(entry.key, next))} />
          </li>
        ))}
      </ul>
    </section>
  )
}
