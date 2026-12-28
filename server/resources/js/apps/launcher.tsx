import type { ReactElement } from 'react'
import { usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import type { SwitcherApp } from '@/features/shell'
import { AppMark } from '@/ui/AppMark'
import { EntryMark } from '@/ui/EntryMark'
import { Badged } from '@/ui/NavBadge'
import { accessStateFor } from '@/ui/accessState'
import { AppIcon } from './icons'
import { entryApp, pluginApp, useInstalledApps } from './installed'
import { visibleApps, type SuiteApp } from './registry'

type LauncherApp = SwitcherApp & { mark: (size: number) => ReactElement }

function withCount(entries: LauncherApp[], count: number | undefined, spoken: (app: string, count: number) => string): LauncherApp[] {
  const [first, ...rest] = entries
  if (!first || !count) return entries
  const badged = (icon: ReactElement) => <Badged count={count}>{icon}</Badged>
  return [{ ...first, spoken: spoken(first.label, count), uncounted: first.icon, icon: badged(<>{first.icon}</>), mark: (size) => badged(first.mark(size)) }, ...rest]
}

export function useLauncher() {
  const t = useT()
  const { me, access, badges } = usePage().props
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
  const entriesOf = (app: (typeof installed)[number]): LauncherApp[] =>
    app.apps.length === 0
      ? [{ ...pluginApp(app), mark: (size) => <AppMark src={app.logo} size={size} /> }]
      : app.apps.map((entry) => ({ ...entryApp(app.id, entry), mark: (size) => <EntryMark icon={entry.icon} size={size} /> }))
  const unread = (app: string, count: number) => t('shell.unread', { app, count })
  const plugins = installed.flatMap((app) => withCount(entriesOf(app), badges?.[app.id], unread))
  const apps = [...visibleApps(me?.isAdmin === true, access).map(describe), ...plugins]
  return { apps, describe }
}
