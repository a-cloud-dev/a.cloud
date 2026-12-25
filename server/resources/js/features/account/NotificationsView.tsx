import { router } from '@inertiajs/react'
import type { NotificationPreference } from '@/types/api'
import { appLabel } from '@/apps/registry'
import { useT } from '@/i18n'
import { Card } from '@/ui/Card'
import { Switch } from '@/ui/Fields'
import { Item, List } from '@/ui/List'
import { AccountPage } from './AccountPage'
import { useInstalledApps } from '@/apps/installed'

export function NotificationsView({ apps }: { apps: NotificationPreference[] }) {
  const t = useT()
  const installed = useInstalledApps()
  return (
    <AccountPage title={t('account.notifications.title')} lead={t('account.notifications.body')}>
      <Card label={t('account.notifications.title')}>
        <div className="px-4">
          <List plain label={t('account.notifications.title')}>
            {apps.map((entry) => (
              <Item
                key={entry.app}
                title={appLabel(entry.app, t, installed)}
                trailing={<Switch checked={entry.enabled} label={appLabel(entry.app, t, installed)} onChange={(enabled) => router.put('/account/notifications', { app: entry.app, enabled }, { preserveScroll: true, preserveState: true, only: ['apps', 'notifications'] })} />}
              />
            ))}
          </List>
        </div>
      </Card>
      <p className="text-sm text-muted-foreground">{t('account.notifications.always')}</p>
    </AccountPage>
  )
}
