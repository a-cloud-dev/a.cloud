import { useState } from 'react'
import { router, useForm } from '@inertiajs/react'
import { CheckIcon, PlugZapIcon, SaveIcon, Trash2Icon } from 'lucide-react'
import type { AiConfirmationPolicy, AiProviderKind, AiSettingsView, AiTestResult } from '@/types/api'
import { useT } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { Checkbox, Switch, TextField } from '@/ui/Fields'
import { Page } from '@/ui/Page'
import { Select, StatusChip, type SelectOption } from '@/ui/kit'
import { notify, notifyError } from '@/ui/dom/snackbar'

const DEFAULT_ENDPOINTS: Readonly<Record<AiProviderKind, string>> = {
  ollama: 'http://127.0.0.1:11434',
  ollama_cloud: 'https://ollama.com',
  open_ai: 'https://api.openai.com/v1',
  anthropic: 'https://api.anthropic.com',
  gemini: 'https://generativelanguage.googleapis.com',
}

const APPS = ['files'] as const

type Draft = {
  enabled: boolean
  provider: AiProviderKind
  endpoint: string
  model: string
  apiKey: string
  clearApiKey: boolean
  confirmation: AiConfirmationPolicy
  disabledApps: string[]
  allowExternalMcp: boolean
}

function draftOf({ enabled, provider, endpoint, model, confirmation, disabledApps, allowExternalMcp }: AiSettingsView): Draft {
  return { enabled, provider, endpoint, model, apiKey: '', clearApiKey: false, confirmation, disabledApps, allowExternalMcp }
}

export function AiSettingsView({ settings }: { settings: AiSettingsView }) {
  const t = useT()
  const { data: form, setData, transform, put, errors, processing } = useForm(draftOf(settings))
  const [result, setResult] = useState<AiTestResult | null>(null)
  const [isTesting, setTesting] = useState(false)
  const patch = (next: Partial<Draft>) => setData((current) => ({ ...current, ...next }))

  const providerOptions: SelectOption<AiProviderKind>[] = [
    { value: 'ollama', label: t('admin.ai.provider.ollama') },
    { value: 'ollama_cloud', label: t('admin.ai.provider.ollama_cloud') },
    { value: 'open_ai', label: t('admin.ai.provider.open_ai') },
    { value: 'anthropic', label: t('admin.ai.provider.anthropic') },
    { value: 'gemini', label: t('admin.ai.provider.gemini') },
  ]

  const confirmOptions: SelectOption<AiConfirmationPolicy>[] = [
    { value: 'write_only', label: t('admin.ai.confirm.write_only') },
    { value: 'always', label: t('admin.ai.confirm.always') },
    { value: 'never', label: t('admin.ai.confirm.never') },
  ]

  const toggleApp = (app: string, allowed: boolean) => {
    const next = allowed ? form.disabledApps.filter((item) => item !== app) : [...form.disabledApps, app]
    patch({ disabledApps: next })
  }

  const save = () => {
    transform((data) => ({ ...data, apiKey: data.apiKey.trim() || null }))
    put('/admin/ai', {
      preserveScroll: true,
      onSuccess: () => {
        patch({ apiKey: '', clearApiKey: false })
        notify(t('admin.ai.saved'))
      },
      onError: () => notifyError(t('shell.ai.failed')),
    })
  }

  const test = () => {
    setTesting(true)
    setResult(null)
    router.post('/admin/ai/test', {}, { preserveScroll: true, onFlash: ({ aiTest }) => setResult(aiTest ?? null), onFinish: () => setTesting(false) })
  }

  return (
    <Page title={t('admin.ai.title')} tab={t('admin.nav.ai')} lead={t('admin.ai.lead')}>
      <div className="grid max-w-220 gap-4">
        <Card className="grid gap-4 p-5">
          <div className="flex items-center justify-between gap-4">
            <span className="text-sm font-medium">{t('admin.ai.enabled')}</span>
            <Switch checked={form.enabled} label={t('admin.ai.enabled')} onChange={(enabled) => patch({ enabled })} />
          </div>
          <div className="flex items-center justify-between gap-4">
            <span className="text-sm font-medium">{t('admin.ai.mcp')}</span>
            <Switch checked={form.allowExternalMcp} label={t('admin.ai.mcp')} onChange={(allowExternalMcp) => patch({ allowExternalMcp })} />
          </div>
        </Card>

        <Card className="grid gap-4 p-5">
          <div className="grid gap-1.5">
            <span className="text-xs font-medium text-muted-foreground">{t('admin.ai.provider')}</span>
            <Select
              label={t('admin.ai.provider')}
              value={form.provider}
              options={providerOptions}
              field
              width={280}
              onChange={(provider) => patch({ provider, endpoint: DEFAULT_ENDPOINTS[provider] })}
            />
          </div>
          <TextField label={t('admin.ai.endpoint')} error={serverError(t, errors.endpoint)} value={form.endpoint} onChange={(event) => patch({ endpoint: event.target.value })} />
          <TextField label={t('admin.ai.model')} error={serverError(t, errors.model)} value={form.model} onChange={(event) => patch({ model: event.target.value })} />
          <div className="grid gap-2">
            <TextField
              type="password"
              label={t('admin.ai.apiKey')}
              helper={settings.hasApiKey ? t('admin.ai.apiKeyPlaceholder') : undefined}
              value={form.apiKey}
              onChange={(event) => patch({ apiKey: event.target.value, clearApiKey: false })}
            />
            {settings.hasApiKey && !form.clearApiKey ? (
              <div className="flex items-center justify-between gap-2">
                <StatusChip tone="success" label={t('admin.ai.apiKeySaved')} />
                <Button variant="text" compact icon={Trash2Icon} onClick={() => patch({ clearApiKey: true, apiKey: '' })}>
                  {t('admin.ai.clearKey')}
                </Button>
              </div>
            ) : null}
          </div>
          <div className="grid gap-1.5">
            <span className="text-xs font-medium text-muted-foreground">{t('admin.ai.confirmation')}</span>
            <Select
              label={t('admin.ai.confirmation')}
              value={form.confirmation}
              options={confirmOptions}
              field
              width={360}
              onChange={(confirmation) => patch({ confirmation })}
            />
          </div>
        </Card>

        <Card className="grid gap-3 p-5">
          <div>
            <h3 className="text-sm font-semibold">{t('admin.ai.apps')}</h3>
            <p className="text-xs text-muted-foreground">{t('admin.ai.appsLead')}</p>
          </div>
          <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
            {APPS.map((app) => {
              const allowed = !form.disabledApps.includes(app)
              return <Checkbox key={app} label={app} checked={allowed} onChange={(event) => toggleApp(app, event.target.checked)} />
            })}
          </div>
        </Card>

        {result ? (
          <Callout tone={result.ok ? 'info' : 'warning'} title={result.message}>
            {result.models.length > 0 ? (
              <div className="mt-2 flex flex-col gap-2">
                <span className="text-xs text-muted-foreground">{t('admin.ai.modelsFound')}</span>
                <div className="flex flex-wrap gap-1.5">
                  {result.models.slice(0, 12).map((name) => (
                    <Button key={name} variant={form.model === name ? 'filled' : 'outlined'} compact icon={form.model === name ? CheckIcon : undefined} onClick={() => patch({ model: name })}>
                      {name}
                    </Button>
                  ))}
                </div>
              </div>
            ) : null}
          </Callout>
        ) : null}

        <div className="flex flex-wrap items-center gap-2.5">
          <Button variant="filled" icon={SaveIcon} disabled={processing} onClick={save}>
            {t('admin.ai.save')}
          </Button>
          <Button variant="outlined" icon={PlugZapIcon} disabled={isTesting} onClick={test}>
            {t('admin.ai.test')}
          </Button>
        </div>
      </div>
    </Page>
  )
}
