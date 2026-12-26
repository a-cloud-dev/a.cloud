import type { SecurityOverview } from '@/types/api'
import { NoticesCard, TwoFactorCard } from '@/features/security'
import { IdentitiesCard } from '@/features/sso'
import { useT } from '@/i18n'
import { AccountPage } from './AccountPage'
import { PasswordCard } from './PasswordCard'

export function SecurityView({ security }: { security: SecurityOverview }) {
  const t = useT()
  return (
    <AccountPage title={t('account.security.title')} tab={t('app.account')} lead={t('account.security.lead')}>
      <NoticesCard notices={security.notices} />
      <TwoFactorCard security={security} />
      <PasswordCard />
      <IdentitiesCard security={security} />
    </AccountPage>
  )
}
