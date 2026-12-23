import { router, usePage } from '@inertiajs/react'
import type { MailAddressView, ProfileView as Profile } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { LocaleSelect } from '@/i18n/LocaleSelect'
import { Card } from '@/ui/Card'
import { ProgressBar } from '@/ui/ProgressBar'
import { Select, StatusChip, Properties, Property } from '@/ui/kit'
import { AccountPage } from './AccountPage'
import { DataCard } from './DataCard'
import { IdentityCard } from './IdentityCard'
import { ThemeChoice } from './ThemeChoice'

const NO_PROFILE: Profile = { timeZone: '', avatarVersion: null, hasPassword: true, canEditIdentity: true }

export function ProfileView({ profile = NO_PROFILE, addresses = [] }: { profile?: Profile; addresses?: MailAddressView[] }) {
  const t = useT()
  const format = useFormat()
  const me = usePage().props.me
  if (!me) return null
  const { used, quota, trashed } = me.usage
  const startPage = me.startPage === 'files' ? 'files' : 'home'
  return (
    <AccountPage title={t('account.profile.title')} lead={t('account.profile.lead')}>
      <IdentityCard me={me} profile={profile} />
      <Card title={t('account.profile.access')} description={t('account.profile.accessBody')}>
        <Properties label={t('account.profile.access')}>
          <Property label={t('account.profile.username')}>{me.username}</Property>
          <Property label={t('account.profile.role')}>
            <StatusChip label={me.isAdmin ? t('account.profile.admin') : t('account.profile.member')} tone={me.isAdmin ? 'primary' : 'neutral'} />
          </Property>
        </Properties>
      </Card>
      <Card title={t('account.mail.title')} description={t('account.mail.body')}>
        {addresses.length === 0 ? (
          <p className="text-sm text-muted-foreground">{t('account.mail.none')}</p>
        ) : (
          <Properties label={t('account.mail.title')}>
            {addresses.map((address) => (
              <Property key={address.id} label={address.kind === 'primary' ? t('account.mail.primary') : t('account.mail.alias')}>
                {address.address}
              </Property>
            ))}
          </Properties>
        )}
      </Card>
      <Card title={t('account.profile.storage')} description={t('account.profile.storageBody')}>
        {quota ? <ProgressBar tone="meter" value={used / quota} label={t('account.profile.storage')} /> : null}
        <p className="text-sm text-muted-foreground">
          {quota ? t('nav.storageUsedOf', { used: format.bytes(used), quota: format.bytes(quota) }) : t('nav.storageUsed', { used: format.bytes(used) })}
          {trashed > 0 ? ` · ${t('account.profile.inTrash', { size: format.bytes(trashed) })}` : ''}
        </p>
      </Card>
      <Card title={t('account.appearance.title')} description={t('account.appearance.body')}>
        <Properties label={t('account.appearance.title')}>
          <Property label={t('account.appearance.theme')}>
            <ThemeChoice />
          </Property>
          <Property label={t('account.startPage')}>
            <Select
              field
              label={t('account.startPage')}
              value={startPage}
              onChange={(page) => router.put('/account/start-page', { page }, { preserveScroll: true })}
              options={[
                { value: 'home', label: t('home.title'), text: t('home.title') },
                { value: 'files', label: t('app.files'), text: t('app.files') },
              ]}
            />
          </Property>
          <Property label={t('common.language')}>
            <LocaleSelect />
          </Property>
        </Properties>
      </Card>
      <DataCard username={me.username} hasPassword={profile.hasPassword} />
    </AccountPage>
  )
}
