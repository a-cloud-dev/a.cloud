import type { ReactNode } from 'react'
import { usePage } from '@inertiajs/react'
import { visibleApps, suiteBottom } from '@/apps/registry'
import { AppIcon } from '@/apps/icons'
import { pluginApp, useInstalledApps } from '@/apps/installed'
import { HomeShell } from '@/features/shell'
import { useT } from '@/i18n'
import { accessStateFor } from '@/ui/useAccess'

export default function HomeLayout({ children }: { children: ReactNode }) {
  const t = useT()
  const { url, props } = usePage()
  const path = new URL(url, 'http://local').pathname
  const installed = useInstalledApps()
  const apps = [
    ...visibleApps(props.me?.isAdmin === true, props.calls, props.instance?.disabledApps, props.access).map((entry) => {
      const state = accessStateFor(props.access, entry.id)
      return {
        id: entry.id,
        href: entry.home,
        label: t(entry.label),
        locked: state.locked ? (state.zoneLabel ?? state.requiredZone ?? 'VPN') : undefined,
        icon: <AppIcon app={entry.id} />,
      }
    }),
    ...installed.map(pluginApp),
  ]
  return (
    <HomeShell apps={apps} bottomItems={suiteBottom(path, t, { mail: props.badges?.mail, chat: props.badges?.chat })}>
      {children}
    </HomeShell>
  )
}
