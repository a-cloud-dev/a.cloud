import { LockIcon } from 'lucide-react'
import { visibleApps } from '@/apps/registry'
import { AppIcon, AppLogo } from '@/apps/icons'
import { useInstalledApps } from '@/apps/installed'
import { useT } from '@/i18n'
import type { AccessContextView } from '@/types/api'
import { Frame } from '@/ui/Box'
import { Icon } from '@/ui/Icon'
import { Tile } from '@/ui/Tile'
import { accessStateFor } from '@/ui/useAccess'

export function AppsRow({
  isAdmin,
  calls,
  disabled,
  access,
}: {
  isAdmin: boolean
  calls: boolean
  disabled?: readonly string[]
  access?: AccessContextView
}) {
  const t = useT()
  const installed = useInstalledApps()
  return (
    <nav aria-label={t('home.apps')} className="grid grid-cols-2 gap-2 sm:grid-cols-4 lg:grid-cols-8">
      {visibleApps(isAdmin, calls, disabled, access)
        .filter((app) => app.id !== 'home')
        .map((app) => {
          const state = accessStateFor(access, app.id)
          if (state.locked) {
            const hint = t('zone.onlyVia', { zone: state.zoneLabel ?? state.requiredZone ?? 'VPN' })
            return (
              <Frame key={app.id} className="border-dashed bg-muted/40">
                <div
                  role="note"
                  title={hint}
                  aria-label={`${t(app.label)} — ${hint}`}
                  className="flex h-control cursor-not-allowed items-center gap-2 px-3 text-sm font-medium text-muted-foreground opacity-70"
                >
                  <AppIcon app={app.id} size={16} />
                  <span className="min-w-0 flex-1 truncate">{t(app.label)}</span>
                  <Icon icon={LockIcon} size={13} className="shrink-0" />
                </div>
              </Frame>
            )
          }
          return (
            <Tile key={app.id} href={app.home} flush className="flex h-control items-center gap-2 px-3 font-medium">
              <AppIcon app={app.id} size={16} />
              <span className="truncate">{t(app.label)}</span>
            </Tile>
          )
        })}
      {installed.map((app) => (
        <Tile key={app.id} href={`/apps/${app.id}`} flush className="flex h-control items-center gap-2 px-3 font-medium">
          <AppLogo src={app.logo} size={16} />
          <span className="truncate">{app.name}</span>
        </Tile>
      ))}
    </nav>
  )
}
