import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { AdminAppView, PluginConfigFieldView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { SelectField, Switch, TextField } from '@/ui/Fields'
import { SettingRow } from '@/ui/SettingRow'

export function changedSettings(fields: readonly PluginConfigFieldView[], saved: Readonly<Record<string, string>>, typed: Readonly<Record<string, string>>): Record<string, string> {
  return Object.fromEntries(
    fields.flatMap(({ key, fieldType }) => {
      const value = typed[key]
      const isKept = value === undefined || value === saved[key] || (fieldType === 'secret' && value === '')
      return isKept ? [] : [[key, value]]
    }),
  )
}

function Field({ field, value, onChange }: { field: PluginConfigFieldView; value: string; onChange: (value: string) => void }) {
  const t = useT()
  if (field.fieldType === 'boolean') return <Switch label={field.label} checked={value === 'true'} onChange={(checked) => onChange(String(checked))} />
  if (field.fieldType === 'select') {
    return (
      <SelectField label={field.label} value={value} onChange={(event) => onChange(event.target.value)}>
        {field.options.map((option) => (
          <option key={option} value={option}>
            {option}
          </option>
        ))}
      </SelectField>
    )
  }
  const isSecret = field.fieldType === 'secret'
  return (
    <TextField
      filled
      label={field.label}
      type={isSecret ? 'password' : field.fieldType === 'url' ? 'url' : 'text'}
      autoComplete={isSecret ? 'new-password' : 'off'}
      helper={isSecret && field.hasValue ? t('store.secretHint') : undefined}
      required={field.required && !(isSecret && field.hasValue)}
      value={value}
      onChange={(event) => onChange(event.target.value)}
    />
  )
}

export function AppSettings({ app }: { app: AdminAppView }) {
  const t = useT()
  const [typed, setTyped] = useState<Record<string, string>>({})
  const changed = changedSettings(app.settings, app.values, typed)
  const save = () => router.put(`/admin/apps/${encodeURIComponent(app.card.id)}/settings`, { values: changed }, { preserveScroll: true, onSuccess: () => setTyped({}) })
  return (
    <form
      className="flex min-w-0 flex-col divide-y divide-border"
      onSubmit={(event) => {
        event.preventDefault()
        save()
      }}
    >
      {app.settings.map((field) => {
        const shown = typed[field.key] ?? (field.fieldType === 'secret' ? '' : (app.values[field.key] ?? field.defaultValue ?? ''))
        return (
          <div key={field.key} className="py-3">
            <SettingRow title={field.label}>
              <div className="w-72 max-w-full">
                <Field field={field} value={shown} onChange={(value) => setTyped({ ...typed, [field.key]: value })} />
              </div>
            </SettingRow>
          </div>
        )
      })}
      <div className="flex justify-end py-3">
        <Button variant="filled" type="submit" disabled={Object.keys(changed).length === 0}>
          {t('store.save')}
        </Button>
      </div>
    </form>
  )
}
