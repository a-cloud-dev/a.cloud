import { useReducer } from 'react'
import { PlusIcon, RefreshCwIcon } from 'lucide-react'
import type { PluginRegistryView, PluginStoreView } from '@/types/api'
import { call } from '@/http/client'
import { useT } from '@/i18n'
import { Frame } from '@/ui/Box'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { TextField } from '@/ui/Fields'
import { StatusChip } from '@/ui/kit'
import { notify, notifyError } from '@/ui/hooks/snackbar'

type Props = {
  registries: PluginRegistryView[]
  syncingId: string | null
  onAdded: (created: PluginRegistryView) => void
  onSync: (registryId: string) => void
  onSynced?: (store: PluginStoreView) => void
}

type FormState = {
  name: string
  url: string
  key: string
  saving: boolean
  unreachable: PluginRegistryView | null
}

const REGISTRY_KEY = /^[0-9a-fA-F]{64}$/

const EMPTY: FormState = { name: '', url: '', key: '', saving: false, unreachable: null }

function merge(state: FormState, patch: Partial<FormState>): FormState {
  return { ...state, ...patch }
}

export function RegistriesPanel({ registries, syncingId, onAdded, onSync }: Props) {
  const t = useT()
  const [form, patch] = useReducer(merge, EMPTY)

  const addRegistry = async () => {
    if (!form.name.trim() || !form.url.trim()) return
    if (!REGISTRY_KEY.test(form.key.trim())) {
      notifyError(t('admin.store.registryKeyRequired'))
      return
    }
    patch({ saving: true })
    try {
      const created = await call<PluginRegistryView>('post', '/admin/store/registries', {
        name: form.name.trim(),
        url: form.url.trim(),
        publicKeyEd25519: form.key.trim(),
      })
      patch({ ...EMPTY, unreachable: created.syncError === null ? null : created })
      onAdded(created)
      if (created.syncError === null) notify(t('admin.store.registryAdded'))
    } catch {
      patch({ saving: false })
      notifyError(t('admin.store.saveFailed'))
    }
  }

  return (
    <Card title={t('admin.store.registries')} description={t('admin.store.registriesBody')}>
      <div className="flex flex-col gap-4">
        {form.unreachable === null || registries.some((found) => found.id === form.unreachable?.id && found.syncedAt !== null) ? null : (
          <Callout tone="danger" title={t('admin.store.registryUnreachable', { name: form.unreachable.name })}>
            <p className="break-words font-mono text-xs">{form.unreachable.syncError}</p>
          </Callout>
        )}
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
        <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
          <TextField label={t('admin.store.registryName')} value={form.name} onChange={(event) => patch({ name: event.target.value })} />
          <TextField label={t('admin.store.registryUrl')} value={form.url} onChange={(event) => patch({ url: event.target.value })} />
          <TextField label={t('admin.store.registryKey')} value={form.key} onChange={(event) => patch({ key: event.target.value })} />
        </div>
        <div className="flex justify-end">
          <Button variant="filled" icon={PlusIcon} disabled={form.saving} onClick={addRegistry}>
            {t('admin.store.addRegistry')}
          </Button>
        </div>
      </div>
    </Card>
  )
}
