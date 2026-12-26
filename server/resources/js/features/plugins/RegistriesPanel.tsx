import { useState } from 'react'
import { PlusIcon, RefreshCwIcon } from 'lucide-react'
import type { PluginRegistryView } from '@/types/api'
import { useT } from '@/i18n'
import { Frame } from '@/ui/Box'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { TextField } from '@/ui/Fields'
import { FormDialog } from '@/ui/FormDialog'
import { StatusChip } from '@/ui/kit'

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
        </>
      )}
    </FormDialog>
  )
}

export function RegistriesPanel({ registries, syncingId, onSync }: Props) {
  const t = useT()
  const [adding, setAdding] = useState(false)
  const unreachable = registries.filter((found) => found.syncError !== null && found.syncedAt === null)

  return (
    <Card title={t('admin.store.registries')} description={t('admin.store.registriesBody')}>
      <div className="flex flex-col gap-4">
        {unreachable.map((found) => (
          <Callout key={found.id} tone="danger" title={t('admin.store.registryUnreachable', { name: found.name })}>
            <p className="break-words font-mono text-xs">{found.syncError}</p>
          </Callout>
        ))}
        {registries.map((reg) => (
          <Frame key={reg.id} className="p-3">
            <div className="flex flex-wrap items-center justify-between gap-3 text-sm">
              <div className="min-w-0 flex-1">
                <p className="font-medium text-foreground">{reg.name}</p>
                <p className="truncate text-xs text-muted-foreground">{reg.url}</p>
              </div>
              <div className="flex items-center gap-2">
                <StatusChip tone="neutral" label={`${reg.pluginCount}`} />
                <Button
                  variant="outlined"
                  compact
                  icon={RefreshCwIcon}
                  disabled={syncingId === reg.id}
                  onClick={() => onSync(reg.id)}
                >
                  {t('admin.store.sync')}
                </Button>
              </div>
            </div>
          </Frame>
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
