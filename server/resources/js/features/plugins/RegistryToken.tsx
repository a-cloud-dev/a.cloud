import { router } from '@inertiajs/react'
import type { PluginRegistryView } from '@/types/api'
import { useT } from '@/i18n'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { SecretField } from '@/ui/Fields'
import { FormDialog } from '@/ui/FormDialog'
import { notify } from '@/ui/dom/snackbar'

const pathOf = (registry: PluginRegistryView) => `/admin/store/registries/${encodeURIComponent(registry.id)}/token`

export function TokenField({ error, required }: { error: string | null; required?: boolean }) {
  const t = useT()
  return <SecretField name="token" label={t(required ? 'admin.store.token' : 'admin.store.tokenOptional')} helper={t('admin.store.tokenHint')} error={error} required={required} />
}

export function EnterToken({ registry, onClose }: { registry: PluginRegistryView; onClose: () => void }) {
  const t = useT()
  return (
    <FormDialog title={t('admin.store.tokenTitle', { name: registry.name })} submit={t('common.save')} action={pathOf(registry)} method="put" done={t('admin.store.tokenSaved')} onClose={onClose}>
      {(error) => <TokenField error={error('token')} required />}
    </FormDialog>
  )
}

export function RemoveToken({ registry, onClose }: { registry: PluginRegistryView; onClose: () => void }) {
  const t = useT()
  const remove = () => {
    onClose()
    router.delete(pathOf(registry), { preserveScroll: true, preserveState: true, onSuccess: () => notify(t('admin.store.tokenRemoved')) })
  }
  return <ConfirmDialog title={t('admin.store.tokenRemoveAsk', { name: registry.name })} description={t('admin.store.tokenRemoveBody')} confirmLabel={t('admin.store.tokenRemove')} onConfirm={remove} onCancel={onClose} />
}
