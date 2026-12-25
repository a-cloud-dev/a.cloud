import { LockIcon } from 'lucide-react'
import { useLauncher } from '@/apps/launcher'
import { useT } from '@/i18n'
import { Frame } from '@/ui/Box'
import { Icon } from '@/ui/Icon'
import { Tile } from '@/ui/Tile'

export function AppsRow() {
  const t = useT()
  const { apps } = useLauncher()
  return (
    <nav aria-label={t('home.apps')} className="grid grid-cols-2 gap-2 sm:grid-cols-4 lg:grid-cols-8">
      {apps
        .filter((app) => app.id !== 'home')
        .map((app) => {
          if (app.locked) {
            const hint = t('zone.onlyVia', { zone: app.locked })
            return (
              <Frame key={app.id} className="border-dashed bg-muted/40">
                <div
                  role="note"
                  title={hint}
                  aria-label={`${app.label} — ${hint}`}
                  className="flex h-control cursor-not-allowed items-center gap-2 px-3 text-sm font-medium text-muted-foreground opacity-70"
                >
                  {app.mark(20)}
                  <span className="min-w-0 flex-1 truncate">{app.label}</span>
                  <Icon icon={LockIcon} size={13} className="shrink-0" />
                </div>
              </Frame>
            )
          }
          return (
            <Tile key={app.id} href={app.href} label={app.spoken} flush className="flex h-control items-center gap-2 px-3 font-medium has-data-wide:gap-5">
              {app.mark(20)}
              <span className="truncate">{app.label}</span>
            </Tile>
          )
        })}
    </nav>
  )
}
