import type { ReactElement } from 'react'
import { usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import type { SwitcherApp } from '@/features/shell'
import { cn } from '@/ui/cn'
import { APP_SIGNALS, SIGNAL_TEXT } from '@/ui/theme/signal'
import { accessStateFor } from '@/ui/useAccess'
import { AppIcon, AppLogo } from './icons'
import { pluginApp, useInstalledApps } from './installed'
import { visibleApps, type SuiteApp } from './registry'

type LauncherApp = SwitcherApp & { mark: (size: number) => ReactElement }

const tint = (signal: keyof typeof SIGNAL_TEXT) => cn('inline-flex *:text-inherit', SIGNAL_TEXT[signal])

export function useLauncher() {
  const t = useT()
  const { me, access } = usePage().props
  const installed = useInstalledApps()
  const describe = (entry: SuiteApp): LauncherApp => {
    const state = accessStateFor(access, entry.id)
    const mark = (size: number) => (
      <span className={tint(APP_SIGNALS[entry.id] ?? 'indigo')}>
        <AppIcon app={entry.id} size={size} />
      </span>
    )
    return {
      id: entry.id,
      href: entry.home,
      label: t(entry.label),
      locked: state.locked ? (state.zoneLabel ?? state.requiredZone ?? 'VPN') : undefined,
      icon: mark(24),
      mark,
    }
  }
  const plugins: LauncherApp[] = installed.map((app) => ({ ...pluginApp(app), mark: (size) => <AppLogo src={app.logo} size={size} /> }))
  const apps = [...visibleApps(me?.isAdmin === true, access).map(describe), ...plugins]
  return { apps, describe }
}
