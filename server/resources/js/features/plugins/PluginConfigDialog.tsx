import { useReducer } from 'react'
import { PlugZapIcon, SaveIcon } from 'lucide-react'
import type { PluginDetailView, PluginTestConnectionResponse } from '@/types/api'
import { call } from '@/http/client'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { Switch, TextField } from '@/ui/Fields'
import { Select, StatusChip, type SelectOption } from '@/ui/kit'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { initialPluginValues } from './pluginConfigValues'

type State = {
  detail: PluginDetailView
  values: Record<string, string>
  clearSecrets: string[]
  minZoneId: string
  outsideUi: 'lock' | 'hide'
  maskMetadata: boolean
  saving: boolean
  testing: boolean
  probe: PluginTestConnectionResponse | null
}

function initial(detail: PluginDetailView): State {
  return {
    detail,
    values: initialPluginValues(detail.plugin.configFields, detail.configValues),
    clearSecrets: [],
    minZoneId: detail.minZoneId,
    outsideUi: detail.outsideUi === 'hide' ? 'hide' : 'lock',
    maskMetadata: detail.maskMetadata,
    saving: false,
    testing: false,
    probe: null,
  }
}

function merge(state: State, patch: Partial<State>): State {
  return { ...state, ...patch }
}

export function PluginConfigDialog({
  detail,
  onClose,
  onSaved,
}: {
  detail: PluginDetailView
  onClose: () => void
  onSaved: () => void
}) {
  const t = useT()
  const [state, patch] = useReducer(merge, detail, initial)
  const pluginId = state.detail.plugin.id

  const zoneOptions: SelectOption<string>[] = state.detail.zones.map((z) => ({
    value: z.id,
    label: `${z.label} (${z.id})`,
  }))
  const outsideOptions: SelectOption<'lock' | 'hide'>[] = [
    { value: 'lock', label: t('admin.network.outside.lock') },
    { value: 'hide', label: t('admin.network.outside.hide') },
  ]

  const save = async () => {
    patch({ saving: true })
    try {
      const updated = await call<PluginDetailView>('put', `/admin/plugins/${encodeURIComponent(pluginId)}/config`, {
        scopeKind: 'instance',
        scopeId: '',
        values: state.values,
        clearSecrets: state.clearSecrets,
        minZoneId: state.minZoneId,
        outsideUi: state.outsideUi,
        maskMetadata: state.maskMetadata,
      })
      patch({ detail: updated, values: initialPluginValues(updated.plugin.configFields, updated.configValues), clearSecrets: [], saving: false })
      notify(t('admin.store.configSaved'))
      onSaved()
    } catch {
      patch({ saving: false })
      notifyError(t('admin.store.saveFailed'))
    }
  }

  const probe = async () => {
    patch({ testing: true })
    try {
      const result = await call<PluginTestConnectionResponse>('post', `/admin/plugins/${encodeURIComponent(pluginId)}/test`)
      patch({ testing: false, probe: result })
    } catch {
      patch({ testing: false, probe: { ok: false, latencyMs: 0, message: t('admin.store.testFailed') } })
    }
  }

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      title={`${state.detail.plugin.name} (${state.detail.plugin.version})`}
      description={state.detail.plugin.description || undefined}
      width={600}
      actions={
        <div className="flex w-full items-center justify-between gap-2">
          <Button variant="outlined" icon={PlugZapIcon} disabled={state.testing} onClick={probe}>
            {t('admin.store.testConnection')}
          </Button>
          <div className="flex items-center gap-2">
            <Button variant="text" onClick={onClose}>
              {t('shell.ai.cancel')}
            </Button>
            <Button variant="filled" icon={SaveIcon} disabled={state.saving} onClick={save}>
              {t('admin.sso.save')}
            </Button>
          </div>
        </div>
      }
    >
      <div className="flex flex-col gap-4">
        {state.probe ? (
          <StatusChip
            tone={state.probe.ok ? 'success' : 'error'}
            label={`${state.probe.message} (${state.probe.latencyMs} ms)`}
          />
        ) : null}
        {state.detail.plugin.configFields.map((field) => {
          const value = state.values[field.key] ?? ''
          const update = (next: string) => patch({
            values: { ...state.values, [field.key]: next },
            clearSecrets: state.clearSecrets.filter((key) => key !== field.key),
          })
          if (field.fieldType === 'boolean') {
            return (
              <div key={field.key} className="flex items-center gap-2">
                <Switch label={field.label} checked={value === 'true'} onChange={(checked) => update(String(checked))} />
                <span>{field.label}</span>
              </div>
            )
          }
          return (
            <TextField
              key={field.key}
              type={field.fieldType === 'secret' ? 'password' : 'text'}
              label={field.label}
              helper={field.fieldType === 'secret' && field.hasValue ? t('admin.store.secretStored') : undefined}
              value={value}
              onChange={(event) => update(event.target.value)}
            />
          )
        })}
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <Select
            label={t('admin.network.minZone')}
            value={state.minZoneId}
            options={zoneOptions}
            field
            onChange={(minZoneId) => patch({ minZoneId })}
          />
          <Select
            label={t('admin.network.outsideUi')}
            value={state.outsideUi}
            options={outsideOptions}
            field
            onChange={(outsideUi) => patch({ outsideUi })}
          />
        </div>
        <Switch
          label={t('admin.network.maskMetadata')}
          checked={state.maskMetadata}
          onChange={(maskMetadata) => patch({ maskMetadata })}
        />
        {state.detail.grants.length > 0 ? (
          <div className="flex flex-wrap gap-1.5">
            {state.detail.grants.map((grant) => (
              <StatusChip key={grant.scope} tone="neutral" label={grant.scope} />
            ))}
          </div>
        ) : null}
      </div>
    </Dialog>
  )
}
