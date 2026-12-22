import { router } from '@inertiajs/react'
import type { AdminAppView, AdminAppVersionView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Item, List } from '@/ui/List'

export function AppVersions({ app }: { app: AdminAppView }) {
  const t = useT()
  const goBack = (version: AdminAppVersionView) =>
    router.post(`/admin/apps/${encodeURIComponent(app.card.id)}/version`, { digest: version.digest, expectedRevision: app.revision, permissions: version.permissions.map((view) => view.permission), turnOn: !app.isEnabled })
  return (
    <List label={t('store.versions')}>
      {app.versions.map((version) => (
        <Item
          key={version.digest}
          title={version.version}
          description={version.isCurrent ? t('store.current') : version.permissions.map((view) => view.title).join(', ')}
          trailing={
            version.isCurrent ? undefined : (
              <Button variant="outlined" onClick={() => goBack(version)}>
                {t(app.isEnabled ? 'store.goBack' : 'store.goBackOn', { version: version.version })}
              </Button>
            )
          }
        />
      ))}
    </List>
  )
}
