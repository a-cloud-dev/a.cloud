import { usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import type { SwitcherApp } from '@/features/shell'
import { Icon, type LucideIcon } from '@/ui/Icon'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { cn } from '@/ui/cn'
import { APP_SIGNALS, SIGNAL_TEXT } from '@/ui/theme/signal'
import { accessStateFor } from '@/ui/useAccess'
import { APP_GLYPHS, AppIcon } from './icons'
import { visibleApps, type SuiteApp } from './registry'

type LauncherApp = SwitcherApp & { glyph: LucideIcon; mark: (size: number) => SwitcherApp['icon'] }

const tint = (signal: keyof typeof SIGNAL_TEXT) => cn('inline-flex *:text-inherit', SIGNAL_TEXT[signal])

const isPluginIcon = (name: string): name is keyof typeof PLUGIN_ICON_GLYPHS => Object.hasOwn(PLUGIN_ICON_GLYPHS, name)
const glyphOf = (icon: string | null) => PLUGIN_ICON_GLYPHS[icon !== null && isPluginIcon(icon) ? icon : 'app']

export function useLauncher() {
  const t = useT()
  const { me, access, pluginApps = [] } = usePage().props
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
      glyph: APP_GLYPHS[entry.id],
      mark,
    }
  }
  const plugins: LauncherApp[] = pluginApps.map((plugin) => {
    const glyph = glyphOf(plugin.icon)
    const mark = (size: number) => (
      <span className="inline-flex flex-none text-primary">
        <Icon icon={glyph} size={size} />
      </span>
    )
    return { id: `plugin:${plugin.id}`, href: plugin.href, label: plugin.name, icon: mark(24), glyph, mark }
  })
  const apps = [...visibleApps(me?.isAdmin === true, access).map(describe), ...plugins]
  return { apps, describe }
}
