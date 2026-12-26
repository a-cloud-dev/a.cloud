import { Head } from '@inertiajs/react'
import type { NotificationPreference } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { NotificationsView } from '@/features/account'
import { useT } from '@/i18n'

export default function Notifications({ apps }: { apps: NotificationPreference[] }) {
  const t = useT()
  return (
    <>
      <Head title={t('account.notifications.title')} />
      <NotificationsView apps={apps} />
    </>
  )
}

Notifications.layout = SuiteLayout
