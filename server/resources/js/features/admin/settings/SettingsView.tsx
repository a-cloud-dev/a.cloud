import { useReducer } from 'react'
import { router } from '@inertiajs/react'
import type { InstanceSettingsView } from '@/types/api'
import { useT, type MessageKey } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { SelectField, Switch, TextField } from '@/ui/Fields'
import { Page } from '@/ui/Page'
import { SettingRow } from '@/ui/SettingRow'
import { notify } from '@/ui/hooks/snackbar'
import { LogoField } from './LogoField'
import { draftOf, expiryOf, isDirty, toggled, type Draft } from './model'

type State = { draft: Draft; errors: Record<string, string>; busy: boolean }
type Action = { type: 'draft'; patch: Partial<Draft> } | { type: 'errors'; errors: Record<string, string> } | { type: 'busy'; on: boolean }

function reduce(state: State, action: Action): State {
  if (action.type === 'draft') return { ...state, draft: { ...state.draft, ...action.patch }, errors: {} }
  if (action.type === 'errors') return { ...state, errors: action.errors, busy: false }
  return { ...state, busy: action.on }
}

const APP_LABELS: Record<string, MessageKey> = {
  calendar: 'app.calendar',
  chat: 'app.chat',
  contacts: 'app.contacts',
  mail: 'app.mail',
  meet: 'app.meet',
}

function Form({ settings }: { settings: InstanceSettingsView }) {
  const t = useT()
  const [state, dispatch] = useReducer(reduce, settings, (start): State => ({ draft: draftOf(start), errors: {}, busy: false }))
  const { draft, errors } = state
  const patch = (next: Partial<Draft>) => dispatch({ type: 'draft', patch: next })
  const save = () => {
    dispatch({ type: 'busy', on: true })
    router.put('/admin/settings', draft, {
      preserveScroll: true,
      onSuccess: () => notify(t('admin.settings.saved')),
      onError: (found) => dispatch({ type: 'errors', errors: found }),
      onFinish: () => dispatch({ type: 'busy', on: false }),
    })
  }
  const field = (key: string, message: MessageKey) => (errors[key] ? t(message) : undefined)
  return (
    <Page
      title={t('admin.settings.title')}
      lead={t('admin.settings.lead')}
      actions={
        <Button variant="filled" disabled={state.busy || !isDirty(draft, settings)} onClick={save}>
          {t('admin.settings.save')}
        </Button>
      }
    >
      <div className="grid gap-4">
        <Card title={t('admin.settings.identity')} description={t('admin.settings.identityBody')}>
          <TextField label={t('admin.settings.name')} value={draft.name} error={field('name', 'admin.settings.error.name')} maxLength={60} onChange={(event) => patch({ name: event.target.value })} />
          <LogoField version={settings.logoVersion} />
        </Card>
        <Card title={t('admin.settings.defaults')} description={t('admin.settings.defaultsBody')}>
          <SelectField label={t('admin.settings.language')} value={draft.language} onChange={(event) => patch({ language: event.target.value })}>
            <option value="en">English</option>
            <option value="de">Deutsch</option>
          </SelectField>
          <SelectField label={t('admin.settings.startPage')} value={draft.startPage} onChange={(event) => patch({ startPage: event.target.value })}>
            <option value="home">{t('home.title')}</option>
            <option value="files">{t('app.files')}</option>
          </SelectField>
        </Card>
        <Card title={t('admin.settings.apps')} description={t('admin.settings.appsBody')}>
          {settings.switchableApps.map((app) => (
            <SettingRow key={app} title={t(APP_LABELS[app] ?? 'app.files')}>
              <Switch label={t('admin.settings.appOn', { app: t(APP_LABELS[app] ?? 'app.files') })} checked={!draft.disabledApps.includes(app)} onChange={(on) => patch({ disabledApps: toggled(draft.disabledApps, app, on) })} />
            </SettingRow>
          ))}
        </Card>
        <Card title={t('admin.settings.sharing')} description={t('admin.settings.sharingBody')}>
          <SettingRow title={t('admin.settings.links')} description={t('admin.settings.linksBody')}>
            <Switch label={t('admin.settings.links')} checked={draft.linksEnabled} onChange={(linksEnabled) => patch({ linksEnabled })} />
          </SettingRow>
          {draft.linksEnabled ? (
            <>
              <SettingRow title={t('admin.settings.password')} description={t('admin.settings.passwordBody')}>
                <Switch label={t('admin.settings.password')} checked={draft.linkPasswordRequired} onChange={(linkPasswordRequired) => patch({ linkPasswordRequired })} />
              </SettingRow>
              <TextField
                label={t('admin.settings.expiry')}
                helper={t('admin.settings.expiryHint')}
                error={field('linkExpiryDays', 'admin.settings.error.expiry')}
                inputMode="numeric"
                value={String(draft.linkExpiryDays)}
                onChange={(event) => patch({ linkExpiryDays: expiryOf(event.target.value) })}
              />
            </>
          ) : null}
        </Card>
      </div>
    </Page>
  )
}

export function SettingsView({ settings }: { settings: InstanceSettingsView }) {
  return <Form key={JSON.stringify(settings)} settings={settings} />
}
