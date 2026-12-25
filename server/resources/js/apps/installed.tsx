import { usePage } from '@inertiajs/react'
import type { SwitcherApp } from '@/features/shell'
import type { AppEntry, InstalledApp } from '@/types/api'
import { useT } from '@/i18n'
import { AppMark } from '@/ui/AppMark'
import { EntryMark } from '@/ui/EntryMark'

export function useInstalledApps(): readonly InstalledApp[] {
  return usePage().props.installedApps ?? []
}

type AppFace = Pick<InstalledApp, 'id' | 'name' | 'logo' | 'apps'>

export function useAppLookup(): (id: string) => AppFace {
  const t = useT()
  const installed = useInstalledApps()
  return (id) => installed.find((app) => app.id === id) ?? { id, name: t('plugin.preparing.unnamed'), logo: null, apps: [] }
}

export const pluginApp = (app: { id: string; name: string; logo?: string | null }): SwitcherApp => ({
  id: `plugin:${app.id}`,
  href: `/apps/${app.id}`,
  label: app.name,
  icon: <AppMark src={app.logo} />,
})

export function currentEntry(apps: readonly AppEntry[], path: string): AppEntry | undefined {
  return apps.filter((entry) => path === entry.href || path.startsWith(`${entry.href}/`)).sort((a, b) => b.href.length - a.href.length)[0]
}

export const entryApp = (plugin: string, entry: AppEntry, size = 28): SwitcherApp => ({
  id: `plugin:${plugin}:${entry.id}`,
  href: entry.href,
  label: entry.name,
  icon: <EntryMark icon={entry.icon} size={size} />,
})
