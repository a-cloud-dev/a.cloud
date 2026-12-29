import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { AdminUser, UnmanagedResourceView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Dialog } from '@/ui/Dialog'
import { notify } from '@/ui/dom/snackbar'
import { SelectField } from '@/ui/Fields'

type Props = { things: UnmanagedResourceView[]; users: AdminUser[] }

const nameOf = (thing: UnmanagedResourceView) => [`${thing.app}: ${thing.kind}`, thing.number].filter(Boolean).join(' ')

function HandOver({ thing, users, onClose }: { thing: UnmanagedResourceView; users: AdminUser[]; onClose: () => void }) {
  const t = useT()
  const [to, setTo] = useState('')
  const finish = () => {
    onClose()
    notify(t('admin.users.unmanaged.done'))
  }
  const give = () => router.put(`/admin/iam/plugin-resources/${thing.id}/manager`, { kind: 'user', id: Number(to) }, { preserveScroll: true, preserveState: true, onSuccess: finish })
  return (
    <Dialog
      onClose={onClose}
      title={t('admin.users.unmanaged.ask', { name: nameOf(thing) })}
      description={t('admin.users.unmanaged.body')}
      confirm={{ label: t('admin.users.unmanaged.open'), run: give, disabled: to === '' }}
    >
      <SelectField label={t('admin.users.unmanaged.to')} value={to} onChange={(event) => setTo(event.target.value)}>
        <option value="" disabled>
          —
        </option>
        {users.map((user) => (
          <option key={user.id} value={user.id}>
            {user.displayName}
          </option>
        ))}
      </SelectField>
    </Dialog>
  )
}

export function UnmanagedThings({ things, users }: Props) {
  const t = useT()
  const format = useFormat()
  const detail = (thing: UnmanagedResourceView) => {
    const date = format.date(thing.createdAt)
    return thing.sharedWith.length > 0 ? t('admin.users.unmanaged.with', { date, people: thing.sharedWith.join(', ') }) : t('admin.users.unmanaged.since', { date })
  }
  const [chosen, setChosen] = useState<UnmanagedResourceView | null>(null)
  if (things.length === 0) return null
  return (
    <Card title={t('admin.users.unmanaged.title')} description={t('admin.users.unmanaged.lead')} className="mt-6" flush>
      <ul>
        {things.map((thing) => (
          <li key={thing.id} className="flex flex-wrap items-center gap-3 border-t border-border px-4 py-2">
            <div className="min-w-60 flex-1">
              <p className="text-base">{nameOf(thing)}</p>
              <p className="text-sm text-muted-foreground">{detail(thing)}</p>
            </div>
            <Button variant="outlined" onClick={() => setChosen(thing)}>
              {t('admin.users.unmanaged.open')}
            </Button>
          </li>
        ))}
      </ul>
      {chosen ? <HandOver thing={chosen} users={users} onClose={() => setChosen(null)} /> : null}
    </Card>
  )
}
