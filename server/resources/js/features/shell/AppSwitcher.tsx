import type { ReactNode } from 'react'
import { useState } from 'react'
import { Link } from '@inertiajs/react'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { Popover } from '@/ui/Popover'
import { useRecent } from '@/ui/hooks/recentItems'
import { HistoryIcon, LayoutGridIcon, LockIcon } from 'lucide-react'

export type SwitcherApp = { id: string; href: string; label: string; icon: ReactNode; locked?: string }

type Props = { apps: readonly SwitcherApp[]; current: string; counts?: Readonly<Record<string, number>> }

export function AppSwitcher({ apps, current, counts = {} }: Props) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const recent = useRecent().slice(0, 4)
  const anyUnread = Object.values(counts).some((count) => count > 0)
  return (
    <Popover
      open={open}
      onOpenChange={setOpen}
      align="end"
      size="menu"
      label={t('app.switcher')}
      trigger={<IconButton icon={LayoutGridIcon} label={t('app.switcher')} tipAlign="end" dot={anyUnread} />}
    >
        <ul aria-label={t('app.switcher')} className="grid grid-cols-3 gap-1">
          {apps.map((app) => (
            <li key={app.id}>
              {app.locked ? (
                <div
                  role="note"
                  title={t('zone.onlyVia', { zone: app.locked })}
                  aria-label={`${app.label} — ${t('zone.onlyVia', { zone: app.locked })}`}
                  className="flex w-full cursor-not-allowed flex-col items-center gap-2 rounded-md p-3 text-sm text-muted-foreground opacity-65"
                >
                  <span className="relative inline-flex">
                    {app.icon}
                    <LockIcon className="absolute -top-1 -right-2 size-3.5 text-muted-foreground" />
                  </span>
                  <span className="truncate">{app.label}</span>
                </div>
              ) : (
                <Link
                  href={app.href}
                  onClick={() => setOpen(false)}
                  aria-current={app.id === current ? 'page' : undefined}
                  className="flex w-full flex-col items-center gap-2 rounded-md p-3 text-sm text-foreground no-underline outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40 aria-[current=page]:bg-accent"
                >
                  <span className="relative inline-flex">
                    {app.icon}
                    {(counts[app.id] ?? 0) > 0 ? <span className="absolute -top-1 -right-3 min-w-4 rounded-sm bg-primary px-1 text-center text-xs font-medium text-primary-foreground tabular-nums">{counts[app.id] > 99 ? '99+' : counts[app.id]}</span> : null}
                  </span>
                  <span className="truncate">{app.label}</span>
                </Link>
              )}
            </li>
          ))}
        </ul>
        {recent.length > 0 ? (
          <section aria-label={t('shell.recent')} className="mt-2 border-t border-border pt-2">
            <h3 className="px-2 pb-1 text-xs font-medium text-muted-foreground">{t('shell.recent')}</h3>
            <ul>
              {recent.map((item) => (
                <li key={item.href}>
                  <Link href={item.href} onClick={() => setOpen(false)} className="flex h-control items-center gap-2 rounded-sm px-2 text-sm text-foreground no-underline outline-none hover:bg-accent focus-visible:bg-accent">
                    <HistoryIcon className="size-4 shrink-0 text-muted-foreground" />
                    <span className="truncate">{item.title}</span>
                  </Link>
                </li>
              ))}
            </ul>
          </section>
        ) : null}
    </Popover>
  )
}
