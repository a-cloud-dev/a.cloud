import type { ReactElement } from 'react'
import { usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import type { SwitcherApp } from '@/features/shell'
import { AppMark } from '@/ui/AppMark'
import { EntryMark } from '@/ui/EntryMark'
import { accessStateFor } from '@/ui/useAccess'
import { AppIcon } from './icons'
import { entryApp, pluginApp, useInstalledApps } from './installed'
import { visibleApps, type SuiteApp } from './registry'

type LauncherApp = SwitcherApp & { mark: (size: number) => ReactElement }

export function useLauncher() {
  const t = useT()
  const { me, access } = usePage().props
  const installed = useInstalledApps()
  const describe = (entry: SuiteApp): LauncherApp => {
    const state = accessStateFor(access, entry.id)
    const mark = (size: number) => <AppIcon app={entry.id} size={size} />
    return {
      id: entry.id,
      href: entry.home,
      label: t(entry.label),
      locked: state.locked ? (state.zoneLabel ?? state.requiredZone ?? 'VPN') : undefined,
      icon: mark(28),
      mark,
    }
  }
  const plugins: LauncherApp[] = installed.flatMap((app) =>
    app.apps.length === 0
      ? [{ ...pluginApp(app), mark: (size) => <AppMark src={app.logo} size={size} /> }]
      : app.apps.map((entry) => ({ ...entryApp(app.id, entry), mark: (size) => <EntryMark icon={entry.icon} size={size} /> })),
  )
  const apps = [...visibleApps(me?.isAdmin === true, access).map(describe), ...plugins]
  return { apps, describe }
}
