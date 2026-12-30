import type { InstanceSettingsView } from '@/types/api'
import { useT, type MessageKey } from '@/i18n'
import { useShowsPosition } from '@/http/useShowsPosition'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { SelectField, Switch, TextField } from '@/ui/Fields'
import { Page } from '@/ui/Page'
import { SettingRow } from '@/ui/SettingRow'
import { useSettingsForm } from '@/ui/hooks/useSettingsForm'
import { LogoField } from './LogoField'
import { draftOf, expiryOf, type Draft } from './model'

function Form({ settings }: { settings: InstanceSettingsView }) {
  const t = useT()
  const showsPosition = useShowsPosition()
  const { data, patch: merge, save, errors, clearErrors, isDirty, processing } = useSettingsForm<Draft>({ start: draftOf(settings), address: '/admin/settings', saved: t('admin.settings.saved') })
  const patch = (next: Partial<Draft>) => {
    merge(next)
    clearErrors()
  }
  const field = (key: keyof Draft, message: MessageKey) => (errors[key] ? t(message) : undefined)
  return (
    <Page
      title={t('admin.settings.title')}
      lead={t('admin.settings.lead')}
      actions={
        <Button variant="filled" disabled={processing || !isDirty} onClick={save}>
          {t('admin.settings.save')}
        </Button>
      }
    >
      <div className="grid gap-4">
        <Card title={t('admin.settings.identity')} description={t('admin.settings.identityBody')}>
          <TextField label={t('admin.settings.name')} value={data.name} error={field('name', 'admin.settings.error.name')} maxLength={60} onChange={(event) => patch({ name: event.target.value })} />
          <LogoField version={settings.logoVersion} />
        </Card>
        <Card title={t('admin.settings.defaults')} description={t('admin.settings.defaultsBody')}>
          <SelectField label={t('admin.settings.language')} value={data.language} onChange={(event) => patch({ language: event.target.value })}>
            <option value="en">English</option>
            <option value="de">Deutsch</option>
          </SelectField>
          <SelectField label={t('admin.settings.startPage')} value={data.startPage} onChange={(event) => patch({ startPage: event.target.value })}>
            <option value="home">{t('home.title')}</option>
            <option value="files">{t('app.files')}</option>
          </SelectField>
        </Card>
        <Card title={t('admin.settings.sharing')} description={t('admin.settings.sharingBody')}>
          <SettingRow title={t('admin.settings.links')} description={t('admin.settings.linksBody')}>
            <Switch label={t('admin.settings.links')} checked={data.linksEnabled} onChange={(linksEnabled) => patch({ linksEnabled })} />
          </SettingRow>
          {data.linksEnabled ? (
            <>
              <SettingRow title={t('admin.settings.password')} description={t('admin.settings.passwordBody')}>
                <Switch label={t('admin.settings.password')} checked={data.linkPasswordRequired} onChange={(linkPasswordRequired) => patch({ linkPasswordRequired })} />
              </SettingRow>
              <TextField
                label={t('admin.settings.expiry')}
                helper={t('admin.settings.expiryHint')}
                error={field('linkExpiryDays', 'admin.settings.error.expiry')}
                inputMode="numeric"
                value={String(data.linkExpiryDays)}
                onChange={(event) => patch({ linkExpiryDays: expiryOf(event.target.value) })}
              />
            </>
          ) : null}
        </Card>
        {showsPosition ? (
        <Card title={t('admin.settings.people')} description={t('admin.settings.peopleBody')}>
          <SettingRow title={t('admin.settings.ownPosition')} description={t('admin.settings.ownPositionBody')}>
            <Switch label={t('admin.settings.ownPosition')} checked={data.ownPosition} onChange={(ownPosition) => patch({ ownPosition })} />
          </SettingRow>
        </Card>
        ) : null}
        <Card title={t('admin.settings.clients')} description={t('admin.settings.clientsBody')}>
          <SettingRow title={t('admin.settings.nextcloud')} description={t('admin.settings.nextcloudBody')}>
            <Switch label={t('admin.settings.nextcloud')} checked={data.nextcloudClients} onChange={(nextcloudClients) => patch({ nextcloudClients })} />
          </SettingRow>
        </Card>
      </div>
    </Page>
  )
}

export function SettingsView({ settings }: { settings: InstanceSettingsView }) {
  return <Form key={JSON.stringify(draftOf(settings))} settings={settings} />
}
