import type { SwitcherApp } from '@/features/shell'
import { pluginUrl } from '@/remote/host/path'
import { Icon } from '@/ui/Icon'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { SideList } from '@/ui/SideList'
import type { PluginRef } from '@/remote/host/session'
import { activeHref } from './activeHref'

const ANY_ORIGIN = 'http://local'

export const pluginBrand = (plugin: PluginRef): SwitcherApp => ({
  id: `plugin:${plugin.id}`,
  href: `/apps/${plugin.id}`,
  label: plugin.name,
  icon: (
    <span className="inline-flex flex-none text-primary">
      <Icon icon={PLUGIN_ICON_GLYPHS[plugin.icon]} size={24} />
    </span>
  ),
})

export function PluginNav({ plugin, path }: { plugin: PluginRef; path: string }) {
  const entries = plugin.nav.flatMap((entry) => {
    const href = pluginUrl(plugin.id, entry.path, ANY_ORIGIN)
    return href === null ? [] : [{ id: entry.path, label: entry.label, icon: PLUGIN_ICON_GLYPHS[entry.icon], href }]
  })
  const active = activeHref(entries.map((entry) => entry.href), path)
  return entries.length === 0 ? null : <SideList items={entries.map((entry) => ({ ...entry, active: entry.href === active }))} />
}
