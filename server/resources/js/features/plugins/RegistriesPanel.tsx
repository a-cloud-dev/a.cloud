import { useState } from 'react'
import { PlusIcon } from 'lucide-react'
import type { PluginRegistryView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { TextField } from '@/ui/Fields'
import { FormDialog } from '@/ui/FormDialog'
import { RegistryRow } from './RegistryRow'
import { TokenField } from './RegistryToken'

type Props = {
  registries: PluginRegistryView[]
  syncingId: string | null
  onSync: (registryId: string) => void
}

function AddRegistryDialog({ onClose }: { onClose: () => void }) {
  const t = useT()
  return (
    <FormDialog title={t('admin.store.addRegistry')} submit={t('admin.store.addRegistry')} action="/admin/store/registries" method="post" done={t('admin.store.registryAdded')} onClose={onClose}>
      {(error) => (
        <>
          <TextField name="name" label={t('admin.store.registryName')} error={error('name')} required />
          <TextField name="url" label={t('admin.store.registryUrl')} error={error('url')} required />
          <TextField name="publicKeyEd25519" label={t('admin.store.registryKey')} helper={t('admin.store.registryKeyRequired')} error={error('publicKeyEd25519')} required />
          <TokenField error={error('token')} />
        </>
      )}
    </FormDialog>
  )
}

export function RegistriesPanel({ registries, syncingId, onSync }: Props) {
  const t = useT()
  const [adding, setAdding] = useState(false)
  const format = useFormat()
  const troubled = registries.filter((found) => found.syncError !== null)

  return (
    <Card label={t('admin.store.tab.registries')}>
      <div className="flex min-w-0 flex-col gap-4">
        {troubled.map((found) => (
          <Callout key={found.id} tone="danger" title={t(found.syncedAt === null ? 'admin.store.registryUnreachable' : 'admin.store.registryTrouble', { name: found.name })}>
            <p className="break-words">{serverError(t, found.syncError)}</p>
          </Callout>
        ))}
        {registries.map((found) =>
          found.isListOld && found.listMadeAt !== null ? (
            <Callout key={found.id} tone="warning" title={t('admin.store.listOld', { name: found.name })}>
              <p>{t('admin.store.listOldBody', { date: format.date(found.listMadeAt) })}</p>
            </Callout>
          ) : null,
        )}
        {registries.map((found) => (
          <RegistryRow key={found.id} registry={found} isSyncing={syncingId === found.id} onSync={() => onSync(found.id)} />
        ))}
        <div className="flex justify-end">
          <Button variant="filled" icon={PlusIcon} onClick={() => setAdding(true)}>
            {t('admin.store.addRegistry')}
          </Button>
        </div>
      </div>
      {adding ? <AddRegistryDialog onClose={() => setAdding(false)} /> : null}
    </Card>
  )
}
