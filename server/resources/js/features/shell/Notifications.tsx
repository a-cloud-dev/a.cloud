import { useRef } from 'react'
import { Link, router, usePage } from '@inertiajs/react'
import type { NotificationItem } from '@/types/api'
import { appLabel } from '@/apps/registry'
import { useInstalledApps } from '@/apps/installed'
import { call } from '@/http/client'
import { useFormat, useLocale, useT } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { notifyFailure } from '@/ui/dom/signedOutNotice'
import { Popover } from '@/ui/Popover'
import { cn } from '@/ui/cn'
import { BellIcon, SettingsIcon } from 'lucide-react'
import { markRead } from './markRead'
import { textOf } from './noticeText'
import { openOverlay, useOverlay } from './overlayState'

function groupsOf(items: readonly NotificationItem[]): [string, NotificationItem[]][] {
  return [...items.reduce((found, item) => found.set(item.app, [...(found.get(item.app) ?? []), item]), new Map<string, NotificationItem[]>())]
}

export function useUnread(): { unread: number; label: string } {
  const t = useT()
  const unread = usePage().props.notifications?.unread ?? 0
  return { unread, label: unread > 0 ? t('shell.notifications.unread', { count: unread }) : t('shell.notifications') }
}

export function Notifications() {
  const t = useT()
  const { unread, label } = useUnread()
  const open = useOverlay() === 'notifications'
  const setOpen = (next: boolean) => openOverlay(next ? 'notifications' : null)
  return (
    <Popover open={open} onOpenChange={setOpen} align="end" size="panel" padding="none" label={t('shell.notifications')} trigger={<IconButton icon={BellIcon} label={label} dot={unread > 0} />}>
      <NotificationList close={() => setOpen(false)} />
    </Popover>
  )
}

export function NotificationList({ close }: { close: () => void }) {
  const t = useT()
  const locale = useLocale()
  const format = useFormat()
  const installed = useInstalledApps()
  const { unread } = useUnread()
  const read = useRef(() => {})
  const items = usePage().props.notifications?.items ?? []
  const mark = async (body: { id?: string; app?: string }) => {
    try {
      await call<null>('post', '/notifications/read', body)
      router.reload({ only: ['notifications'] })
    } catch (failure) {
      notifyFailure(failure)
    }
  }
  return (
    <>
      <div className="flex h-row items-center justify-between border-b border-border pr-1 pl-3">
        <h2 className="text-sm font-semibold">{t('shell.notifications')}</h2>
        <div className="flex items-center">
          {unread > 0 ? (
            <Button compact onClick={() => void mark({})}>
              {t('shell.notifications.readAll')}
            </Button>
          ) : null}
          <IconButton small icon={SettingsIcon} label={t('shell.notifications.settings')} onClick={() => { close(); router.visit('/account/notifications') }} />
        </div>
      </div>
      {items.length === 0 ? (
        <p className="px-3 py-6 text-center text-sm text-muted-foreground">{t('shell.notifications.none')}</p>
      ) : (
        <div className="scroll-thin max-h-96 overflow-y-auto">
          {groupsOf(items).map(([app, group]) => (
            <section key={app} aria-label={appLabel(app, t, installed)}>
              <div className="flex h-8 items-center justify-between bg-sidebar pr-1 pl-3">
                <h3 className="text-xs font-medium text-muted-foreground">{appLabel(app, t, installed)}</h3>
                {group.some((item) => !item.read) ? (
                  <Button compact onClick={() => void mark({ app })}>
                    {t('shell.notifications.markRead')}
                  </Button>
                ) : null}
              </div>
              <ul className="divide-y divide-border">
                {group.map((item) => (
                  <li key={item.id}>
                    <Link
                      href={item.href ?? '/home'}
                      onClick={() => {
                        close()
                        if (!item.read) read.current = markRead({ id: item.id })
                      }}
                      onFinish={() => read.current()}
                      className={cn('flex gap-3 px-3 py-2 text-sm text-foreground no-underline outline-none hover:bg-sidebar focus-visible:bg-accent', item.read && 'text-muted-foreground')}
                    >
                      <span className="min-w-0 flex-1">
                        <span className="block text-sm wrap-anywhere">{textOf(item, t, locale)}</span>
                        <span className="block text-xs text-muted-foreground">{format.modified(item.at)}</span>
                      </span>
                      {item.read ? null : <span aria-hidden className="mt-1.5 size-2 shrink-0 rounded-full bg-primary" />}
                    </Link>
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
      )}
    </>
  )
}
