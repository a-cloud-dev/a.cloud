import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { ManagedThing, ManagerKeyView, ManagerView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { TextField } from '@/ui/Fields'
import { FormDialog } from '@/ui/FormDialog'
import { Item, List } from '@/ui/List'
import { StatusChip } from '@/ui/kit'
import { ABILITIES, STATES, isEnded, isOffered } from './model'
import { NewKeyDialog } from './NewKeyDialog'
import { RunningSets } from './RunningSets'

type Open = 'key' | 'end' | null

function KeyRow({ entry }: { entry: ManagerKeyView }) {
  const t = useT()
  const format = useFormat()
  const [isRevoking, setRevoking] = useState(false)
  const may = entry.abilities.filter(isOffered).map((one) => t(ABILITIES[one].label))
  const used = entry.lastUsedAt === null ? t('admin.managers.neverUsed') : t('admin.managers.lastUsed', { day: format.date(entry.lastUsedAt) })
  const lasts = isEnded(entry) ? null : t('admin.managers.until', { day: format.date(entry.expiresAt) })
  const reach = entry.apps.length === 0 ? null : t('admin.managers.onlyApps', { apps: entry.apps.join(', ') })
  const state = STATES[entry.state]
  return (
    <>
      <Item
        title={entry.name}
        description={[may.join(', '), reach, entry.takesOver ? t('admin.managers.takesOverShort') : null, lasts, used].filter(Boolean).join(' · ')}
        wrap
        trailing={
          <>
            <StatusChip label={t(state.label)} tone={state.tone} />
            {isEnded(entry) ? null : <Button onClick={() => setRevoking(true)}>{t('admin.managers.revoke')}</Button>}
          </>
        }
      />
      {isRevoking ? (
        <FormDialog title={t('admin.managers.revokeTitle', { name: entry.name })} description={t('admin.managers.revokeBody')} action={`/admin/managers/keys/${entry.id}/end`} method="put" submit={t('admin.managers.revoke')} done={t('admin.managers.revoked')} onClose={() => setRevoking(false)}>
          {(error) => <TextField name="reason" label={t('admin.managers.why')} error={error('reason')} maxLength={300} required autoFocus autoComplete="off" />}
        </FormDialog>
      ) : null}
    </>
  )
}

const names = (things: readonly ManagedThing[]) => things.map((one) => one.name).join(', ')

export function ManagerCard({ manager, apps }: { manager: ManagerView; apps: readonly ManagedThing[] }) {
  const t = useT()
  const [open, setOpen] = useState<Open>(null)
  const close = () => setOpen(null)
  const owned = [...manager.apps, ...manager.sources, ...manager.pools]
  const end = () => router.delete(`/admin/managers/${manager.id}/management`, { preserveScroll: true, onFinish: close })
  return (
    <Card
      title={manager.id}
      description={owned.length === 0 ? t('admin.managers.managesNothing') : t('admin.managers.manages', { things: names(owned) })}
      actions={
        <>
          {owned.length > 0 ? <Button onClick={() => setOpen('end')}>{t('admin.managers.endAll')}</Button> : null}
          <Button variant="outlined" onClick={() => setOpen('key')}>
            {t('admin.managers.new')}
          </Button>
        </>
      }
    >
      {manager.running.length > 0 ? (
        <List label={t('admin.managers.runsOf', { name: manager.id })}>
          <RunningSets manager={manager} />
        </List>
      ) : null}
      <List label={t('admin.managers.keysOf', { name: manager.id })}>
        {manager.keys.map((entry) => (
          <KeyRow key={entry.id} entry={entry} />
        ))}
      </List>
      {open === 'key' ? <NewKeyDialog manager={manager.id} apps={apps} onClose={close} /> : null}
      {open === 'end' ? <ConfirmDialog title={t('admin.managers.endAllTitle', { name: manager.id })} description={t('admin.managers.endAllBody', { things: names(owned) })} confirmLabel={t('admin.managers.endAll')} onConfirm={end} onCancel={close} /> : null}
    </Card>
  )
}
