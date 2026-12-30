import { Fragment, useState } from 'react'
import { router } from '@inertiajs/react'
import type { AdminUser, UnmanagedResourceView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { Dialog } from '@/ui/Dialog'
import { notify } from '@/ui/dom/snackbar'
import { SelectField } from '@/ui/Fields'
import { nameAmong } from './users/nameAmong'

type Props = { things: UnmanagedResourceView[]; users: AdminUser[] }

const STATES = { handingOver: 'admin.users.unmanaged.handingOver', deleting: 'admin.users.unmanaged.deleting' } as const
const DELAYS = { noAnswer: 'admin.users.unmanaged.noAnswer', appIsOff: 'admin.users.unmanaged.appIsOff' } as const

const nameOf = (thing: UnmanagedResourceView) => [`${thing.app}: ${thing.left?.name ?? thing.kind}`, thing.number].filter(Boolean).join(' ')
const isOpen = (thing: UnmanagedResourceView) => thing.left === null || thing.left.state === 'undecided'

function HandOver({ thing, users, onClose }: { thing: UnmanagedResourceView; users: AdminUser[]; onClose: () => void }) {
  const t = useT()
  const [to, setTo] = useState('')
  const finish = () => {
    onClose()
    notify(t(thing.left ? 'admin.users.unmanaged.handingOver' : 'admin.users.unmanaged.done'))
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
            {nameAmong(users, user)}
          </option>
        ))}
      </SelectField>
    </Dialog>
  )
}

function DeleteLeft({ thing, onClose }: { thing: UnmanagedResourceView; onClose: () => void }) {
  const t = useT()
  const remove = () => router.delete(`/admin/iam/plugin-resources/${thing.id}`, { preserveScroll: true, preserveState: true, onSuccess: onClose })
  return <ConfirmDialog title={t('admin.users.unmanaged.deleteAsk', { name: nameOf(thing) })} description={t('admin.users.unmanaged.deleteBody', { app: thing.app })} confirmLabel={t('admin.users.unmanaged.delete')} onConfirm={remove} onCancel={onClose} />
}

const takeBack = (thing: UnmanagedResourceView) => router.delete(`/admin/iam/plugin-resources/${thing.id}/decision`, { preserveScroll: true, preserveState: true })

function useDetail() {
  const t = useT()
  const format = useFormat()
  const about = ({ app, kind, left, createdAt, sharedWith }: UnmanagedResourceView) => {
    if (left === null) {
      const date = format.date(createdAt)
      return sharedWith.length > 0 ? t('admin.users.unmanaged.with', { date, people: sharedWith.join(', ') }) : t('admin.users.unmanaged.since', { date })
    }
    if (left.state !== 'undecided') return [t(STATES[left.state]), left.delay ? t(DELAYS[left.delay], { app }) : null, left.mayBeDone ? t('admin.users.unmanaged.mayBeDone') : null].filter(Boolean).join('. ')
    return [left.name === null ? null : kind, left.size === null ? null : format.bytes(left.size), t('admin.users.unmanaged.kept', { date: format.date(left.at) })].filter(Boolean).join(' · ')
  }
  return (thing: UnmanagedResourceView) => (thing.isUnanswered ? `${about(thing)}. ${t(DELAYS.noAnswer, { app: thing.app })}` : about(thing))
}

export function UnmanagedThings({ things, users }: Props) {
  const t = useT()
  const detail = useDetail()
  const [chosen, setChosen] = useState<UnmanagedResourceView | null>(null)
  const [unwanted, setUnwanted] = useState<UnmanagedResourceView | null>(null)
  if (things.length === 0) return null
  return (
    <Card title={t('admin.users.unmanaged.title')} description={t('admin.users.unmanaged.lead')} className="mt-6" flush>
      <ul>
        {things.map((thing) => (
          <Fragment key={thing.id}>
            <li className="flex flex-wrap items-center gap-3 border-t border-border px-4 py-2">
              <div className="min-w-60 flex-1">
                <p className="text-base wrap-anywhere">{nameOf(thing)}</p>
                <p className="text-sm text-muted-foreground">{detail(thing)}</p>
              </div>
              {isOpen(thing) ? (
                <>
                  {thing.left ? (
                    <Button variant="text" onClick={() => setUnwanted(thing)}>
                      {t('admin.users.unmanaged.delete')}
                    </Button>
                  ) : null}
                  <Button variant="outlined" onClick={() => setChosen(thing)}>
                    {t('admin.users.unmanaged.open')}
                  </Button>
                </>
              ) : (
                <Button variant="text" onClick={() => takeBack(thing)}>
                  {t('admin.users.unmanaged.takeBack')}
                </Button>
              )}
            </li>
            {thing.moreOfApp > 0 ? <li className="px-4 pb-2 text-sm text-muted-foreground">{t('admin.users.unmanaged.more', { n: thing.moreOfApp, app: thing.app })}</li> : null}
          </Fragment>
        ))}
      </ul>
      {chosen ? <HandOver thing={chosen} users={users} onClose={() => setChosen(null)} /> : null}
      {unwanted ? <DeleteLeft thing={unwanted} onClose={() => setUnwanted(null)} /> : null}
    </Card>
  )
}
