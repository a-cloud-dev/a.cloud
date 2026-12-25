import { Head } from '@inertiajs/react'
import SuiteLayout from '@/layouts/SuiteLayout'
import { PermissionsView, type PermissionsData } from '@/features/admin'
import { useT } from '@/i18n'

export default function Permissions(props: PermissionsData) {
  const t = useT()
  return (
    <>
      <Head title={t('admin.nav.permissions')} />
      <PermissionsView {...props} />
    </>
  )
}

Permissions.layout = SuiteLayout
