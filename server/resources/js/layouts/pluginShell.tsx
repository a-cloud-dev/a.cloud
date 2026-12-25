import { pluginUrl } from '@/remote/host/path'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { SideList } from '@/ui/SideList'
import type { PluginRef } from '@/remote/host/session'
import type { NavTab } from '@/ui/hooks/appBar'
import { activeHref } from './activeHref'

const ANY_ORIGIN = 'http://local'

export function pluginTabs(plugin: PluginRef, path: string): (NavTab & { href: string })[] {
  const entries = plugin.nav.flatMap((entry) => {
    const href = pluginUrl(plugin.id, entry.path, ANY_ORIGIN)
    return href === null ? [] : [{ label: entry.label, icon: entry.icon, href }]
  })
  const active = activeHref(entries.map((entry) => entry.href), path)
  return entries.map((entry) => ({ ...entry, active: entry.href === active }))
}

export function PluginNav({ plugin, path }: { plugin: PluginRef; path: string }) {
  const entries = pluginTabs(plugin, path).map((tab, at) => ({ ...tab, id: tab.href, icon: PLUGIN_ICON_GLYPHS[plugin.nav[at]?.icon ?? 'list'] }))
  return entries.length === 0 ? null : <SideList items={entries} />
}
