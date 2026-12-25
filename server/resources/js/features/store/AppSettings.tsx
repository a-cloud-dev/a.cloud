import { router } from '@inertiajs/react'
import { useState, type FormEvent } from 'react'
import type { AdminSettingView } from '@/types/api'
import { useT, type Translator } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { SelectField, Switch, TextField } from '@/ui/Fields'
import { SettingRow } from '@/ui/SettingRow'
import { notify } from '@/ui/hooks/snackbar'

type Value = AdminSettingView['value']
type Edits = Readonly<Record<string, Value>>
type Editing = { step: 'editing'; faults: Readonly<Record<string, string>> }
type Progress = Editing | { step: 'saving' }

const EDITING: Editing = { step: 'editing', faults: {} }

const FAULTS = ['required', 'number', 'choice', 'long'] as const

function faultOf(t: Translator, code: string | undefined): string | undefined {
  if (code === undefined) return undefined
  const known = FAULTS.find((fault) => fault === code)
  return t(known ? `store.settings.error.${known}` : 'store.settings.error.invalid')
}

const written = (value: Value | undefined) => String(value ?? '')

function isPending(setting: AdminSettingView, edits: Edits): boolean {
  if (setting.isMissing) return true
  const edit = edits[setting.name]
  if (edit === undefined) return false
  return setting.kind === 'switch' ? edit !== (setting.value === true) : written(edit).trim() !== written(setting.value)
}

function valueOf(setting: AdminSettingView, edits: Edits): Value {
  const value = edits[setting.name] ?? setting.value
  return setting.kind === 'switch' ? value === true : written(value)
}

type FieldProps = { setting: AdminSettingView; value: Value; error?: string; onChange: (value: Value) => void }

function Field({ setting, value, error, onChange }: FieldProps) {
  const t = useT()
  const { hint, example, kind } = setting
  const label = setting.required && kind !== 'switch' ? t('store.settings.requiredLabel', { label: setting.label }) : setting.label
  const helper = [hint, example === null ? null : t('store.settings.example', { example })].filter(Boolean).join(' ') || undefined
  if (kind === 'switch')
    return (
      <SettingRow title={label} description={error ?? helper}>
        <Switch label={label} checked={value === true} onChange={onChange} />
      </SettingRow>
    )
  if (kind === 'choice')
    return (
      <SelectField label={label} value={written(value)} error={error} helper={helper} onChange={(event) => onChange(event.target.value)}>
        {setting.required && value !== '' ? null : <option value="">{t('store.settings.choose')}</option>}
        {setting.choices.map((choice) => (
          <option key={choice.value} value={choice.value}>
            {choice.label}
          </option>
        ))}
      </SelectField>
    )
  return <TextField label={label} value={written(value)} error={error} helper={helper} inputMode={kind === 'number' ? 'numeric' : undefined} autoComplete="off" onChange={(event) => onChange(event.target.value)} />
}

export function AppSettings({ id, settings }: { id: string; settings: readonly AdminSettingView[] }) {
  const t = useT()
  const [edits, setEdits] = useState<Edits>({})
  const [progress, setProgress] = useState<Progress>(EDITING)
  const isSaving = progress.step === 'saving'
  const { faults } = progress.step === 'saving' ? EDITING : progress
  const pending = settings.filter((setting) => isPending(setting, edits))
  const save = (event: FormEvent) => {
    event.preventDefault()
    const values = Object.fromEntries(pending.map((setting) => [setting.name, valueOf(setting, edits)]))
    router.put(
      `/admin/plugins/${encodeURIComponent(id)}/component-settings`,
      { values },
      {
        preserveScroll: true,
        onStart: () => setProgress({ step: 'saving' }),
        onFinish: () => setProgress((now) => (now.step === 'saving' ? EDITING : now)),
        onError: (found) => setProgress({ step: 'editing', faults: found }),
        onSuccess: () => {
          setEdits({})
          setProgress(EDITING)
          notify(t('store.settings.saved'))
        },
      },
    )
  }
  return (
    <form onSubmit={save} noValidate>
      <Card
        label={t('store.settings')}
        footer={
          <Button type="submit" variant="filled" disabled={isSaving || pending.length === 0}>
            {t('store.settings.save')}
          </Button>
        }
      >
        <div className="grid max-w-160 gap-5">
          {settings.map((setting) => (
            <Field key={setting.name} setting={setting} value={valueOf(setting, edits)} error={faultOf(t, faults[setting.name])} onChange={(value) => setEdits({ ...edits, [setting.name]: value })} />
          ))}
        </div>
      </Card>
    </form>
  )
}
