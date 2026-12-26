import { Head } from '@inertiajs/react'
import type { AdminSecurityOverview, EnrolledUser, ProviderView, SsoSettings } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { AdminSsoView } from '@/features/sso'
import { useT } from '@/i18n'

export default function Sso({
  providers,
  settings,
  enrolled,
  security,
}: {
  providers: ProviderView[]
  settings: SsoSettings
  enrolled: EnrolledUser[]
  security: AdminSecurityOverview
}) {
  const t = useT()
  return (
    <>
      <Head title={t('admin.nav.security')} />
      <AdminSsoView providers={providers} settings={settings} enrolled={enrolled} security={security} />
    </>
  )
}

Sso.layout = SuiteLayout
