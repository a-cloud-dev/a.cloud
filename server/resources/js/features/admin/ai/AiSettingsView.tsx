import { useReducer } from 'react'
import { CheckIcon, PlugZapIcon, SaveIcon, Trash2Icon } from 'lucide-react'
import type { AiConfirmationPolicy, AiProviderKind, AiSettingsView, AiTestResult } from '@/types/api'
import { call } from '@/http/client'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { Checkbox, Switch, TextField } from '@/ui/Fields'
import { Page } from '@/ui/Page'
import { Select, StatusChip, type SelectOption } from '@/ui/kit'
import { notify, notifyError } from '@/ui/hooks/snackbar'

const DEFAULT_ENDPOINTS: Readonly<Record<AiProviderKind, string>> = {
  ollama: 'http://127.0.0.1:11434',
  ollama_cloud: 'https://ollama.com',
  open_ai: 'https://api.openai.com/v1',
  anthropic: 'https://api.anthropic.com',
  gemini: 'https://generativelanguage.googleapis.com',
}

const APPS = ['files', 'office', 'mail', 'calendar', 'chat', 'contacts'] as const

type FormState = {
  enabled: boolean
  provider: AiProviderKind
  endpoint: string
  model: string
  apiKey: string
  hasApiKey: boolean
  clearApiKey: boolean
  confirmation: AiConfirmationPolicy
  disabledApps: readonly string[]
  allowExternalMcp: boolean
  saving: boolean
  testing: boolean
  testResult: AiTestResult | null
}

function initial(settings: AiSettingsView): FormState {
  return {
    enabled: settings.enabled,
    provider: settings.provider,
    endpoint: settings.endpoint,
    model: settings.model,
    apiKey: '',
    hasApiKey: settings.hasApiKey,
    clearApiKey: false,
    confirmation: settings.confirmation,
    disabledApps: settings.disabledApps,
    allowExternalMcp: settings.allowExternalMcp,
    saving: false,
    testing: false,
    testResult: null,
  }
}

function merge(state: FormState, patch: Partial<FormState>): FormState {
  return { ...state, ...patch }
}

export function AiSettingsView({ settings }: { settings: AiSettingsView }) {
  const t = useT()
  const [form, patch] = useReducer(merge, settings, initial)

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

  const save = async () => {
    patch({ saving: true })
    try {
      const updated = await call<AiSettingsView>('put', '/admin/ai', {
        enabled: form.enabled,
        provider: form.provider,
        endpoint: form.endpoint,
        model: form.model,
        apiKey: form.apiKey.trim() || null,
        clearApiKey: form.clearApiKey,
        confirmation: form.confirmation,
        disabledApps: form.disabledApps,
        allowExternalMcp: form.allowExternalMcp,
      })
      patch({
        ...initial(updated),
        saving: false,
        testResult: form.testResult,
      })
      notify(t('admin.ai.saved'))
    } catch {
      patch({ saving: false })
      notifyError(t('shell.ai.failed'))
    }
  }

  const test = async () => {
    patch({ testing: true, testResult: null })
    try {
      const result = await call<AiTestResult>('post', '/admin/ai/test', {})
      patch({ testing: false, testResult: result })
    } catch {
      patch({ testing: false, testResult: { ok: false, message: t('shell.ai.failed'), models: [] } })
    }
  }

  return (
    <Page title={t('admin.ai.title')} lead={t('admin.ai.lead')}>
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
          <TextField label={t('admin.ai.endpoint')} value={form.endpoint} onChange={(event) => patch({ endpoint: event.target.value })} />
          <TextField label={t('admin.ai.model')} value={form.model} onChange={(event) => patch({ model: event.target.value })} />
          <div className="grid gap-2">
            <TextField
              type="password"
              label={t('admin.ai.apiKey')}
              helper={form.hasApiKey ? t('admin.ai.apiKeyPlaceholder') : undefined}
              value={form.apiKey}
              onChange={(event) => patch({ apiKey: event.target.value, clearApiKey: false })}
            />
            {form.hasApiKey && !form.clearApiKey ? (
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

        {form.testResult ? (
          <Callout tone={form.testResult.ok ? 'info' : 'warning'} title={form.testResult.message}>
            {form.testResult.models.length > 0 ? (
              <div className="mt-2 flex flex-col gap-2">
                <span className="text-xs text-muted-foreground">{t('admin.ai.modelsFound')}</span>
                <div className="flex flex-wrap gap-1.5">
                  {form.testResult.models.slice(0, 12).map((name) => (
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
          <Button variant="filled" icon={SaveIcon} disabled={form.saving} onClick={() => void save()}>
            {t('admin.ai.save')}
          </Button>
          <Button variant="outlined" icon={PlugZapIcon} disabled={form.testing} onClick={() => void test()}>
            {t('admin.ai.test')}
          </Button>
        </div>
      </div>
    </Page>
  )
}
