import { router } from '@inertiajs/react'
import type { AdminAppView, AdminAppVersionView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Item, List } from '@/ui/List'

export function AppVersions({ app, readOnly = false }: { app: AdminAppView; readOnly?: boolean }) {
  const t = useT()
  const goBack = (version: AdminAppVersionView) =>
    router.post(`/admin/apps/${encodeURIComponent(app.card.id)}/version`, { digest: version.digest, expectedRevision: app.revision, permissions: version.permissions.map((view) => view.permission), connections: version.connections.map((view) => view.edge), turnOn: !app.isEnabled })
  const summary = (version: AdminAppVersionView) => {
    const names = version.connections.map((view) => view.name).join(', ')
    const uses = names ? `${t('store.connects')} ${names}` : ''
    if (version.unusable) {
      const isPackage = version.unusable === 'damaged' || version.unusable === 'missing'
      const isUnknown = version.unusable === 'needsApp' && version.blockedBy.length === 0
      const fault = t(isUnknown ? 'store.fault.needsUnknownApp' : `store.fault.${version.unusable}`, { apps: version.blockedBy.join(', ') })
      if (version.isCurrent) return `${t('store.current')} · ${fault}`
      return isPackage ? `${fault} ${t('store.noWayBack')}` : fault
    }
    if (version.isCurrent) return t('store.current')
    return [version.permissions.map((view) => view.title).join(', '), uses].filter(Boolean).join(' · ')
  }
  return (
    <List label={t('store.versions')}>
      {app.versions.map((version) => (
        <Item
          key={version.digest}
          title={version.version}
          description={summary(version)}
          trailing={
            readOnly || version.isCurrent || version.unusable ? undefined : (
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
