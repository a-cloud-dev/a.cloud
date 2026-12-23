import { usePage } from '@inertiajs/react'
import type { SwitcherApp } from '@/features/shell'
import type { InstalledApp } from '@/types/api'
import { AppMark } from '@/ui/AppMark'

export function useInstalledApps(): readonly InstalledApp[] {
  return usePage().props.installedApps ?? []
}

export const pluginApp = (app: { id: string; name: string; logo?: string | null }): SwitcherApp => ({
  id: `plugin:${app.id}`,
  href: `/apps/${app.id}`,
  label: app.name,
  icon: <AppMark src={app.logo} />,
})
