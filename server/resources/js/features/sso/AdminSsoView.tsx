import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { AdminSecurityOverview, EnrolledUser, ProviderView, SsoSettings } from '@/types/api'
import { whenConfirmed } from '@/http/confirmation'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { Empty } from '@/ui/Empty'
import { Switch } from '@/ui/Fields'
import { Page } from '@/ui/Page'
import { SettingRow } from '@/ui/SettingRow'
import { closes } from '@/ui/closes'
import { PasswordPolicyCard } from './PasswordPolicyCard'
import { SessionsCard } from './SessionsCard'
import { TokensCard } from './TokensCard'
import { AdminSecurityCard } from './AdminSecurityCard'
import { ProviderCard } from './ProviderCard'
import { ProviderDialog } from './ProviderDialog'
import { draftOf, emptyDraft } from './draft'
import { PlusIcon } from 'lucide-react'

type Editing = { id: number | null; provider: ProviderView | null } | null

type Props = { providers: ProviderView[]; settings: SsoSettings; enrolled: EnrolledUser[]; security: AdminSecurityOverview }

export function AdminSsoView({ providers, settings, enrolled, security }: Props) {
  const t = useT()
  const [editing, setEditing] = useState<Editing>(null)
  const add = (
    <Button variant="filled" icon={PlusIcon} onClick={() => setEditing({ id: null, provider: null })}>
      {t('admin.sso.new')}
    </Button>
  )
  return (
    <Page title={t('admin.sso.title')} lead={t('admin.sso.lead')}>
      <div className="grid gap-4">
        <Card title={t('admin.sso.providers')} description={t('admin.sso.providersBody')} actions={providers.length > 0 ? add : undefined}>
          {providers.length === 0 ? (
            <Empty layout="note" title={t('admin.sso.noneTitle')} action={add}>
              {t('admin.sso.none')}
            </Empty>
          ) : (
            <div className="grid gap-3">
              {providers.map((provider) => (
                <ProviderCard key={provider.id} provider={provider} onEdit={() => setEditing({ id: provider.id, provider })} />
              ))}
            </div>
          )}
        </Card>
        <Card title={t('admin.sso.policy')} description={t('admin.sso.policyBody')}>
          <SettingRow title={t('admin.sso.only')} description={t('admin.sso.onlyHint')}>
            <Switch checked={settings.ssoOnly} label={t('admin.sso.only')} onChange={(checked) => whenConfirmed((onError) => router.put('/admin/sso/settings', { ssoOnly: checked, twoFactorPolicy: settings.twoFactorPolicy }, { preserveScroll: true, onError }))} />
          </SettingRow>
          <p className="text-sm text-muted-foreground">{t('admin.sso.internal', { state: settings.allowPrivateNetworks ? t('admin.sso.internal.on') : t('admin.sso.internal.off') })}</p>
        </Card>
        <PasswordPolicyCard minLength={security.passwordMinLength} />
        <AdminSecurityCard settings={settings} enrolled={enrolled} />
        <SessionsCard overview={security} />
        <TokensCard users={security.tokenUsers} />
        <Callout title={t('admin.security.rateTitle')}>{t('admin.security.rateBody')}</Callout>
      </div>
      {editing ? <ProviderDialog key={editing.id ?? 'new'} id={editing.id} initial={editing.provider ? draftOf(editing.provider) : emptyDraft} callback={editing.provider?.callbackUrl ?? null} onClose={() => setEditing(closes(editing))} /> : null}
    </Page>
  )
}
