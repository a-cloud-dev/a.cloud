import { useState } from 'react'
import { Link, router, usePage } from '@inertiajs/react'
import type { NotificationItem } from '@/types/api'
import { appLabel } from '@/apps/registry'
import { useInstalledApps } from '@/apps/installed'
import { call } from '@/http/client'
import { useFormat, useT, type Translator } from '@/i18n'
import { deviceLabel } from '@/i18n/device'
import { Button, IconButton } from '@/ui/Button'
import { notifyError } from '@/ui/hooks/snackbar'
import { Popover } from '@/ui/Popover'
import { cn } from '@/ui/cn'
import { BellIcon, SettingsIcon } from 'lucide-react'

const CALENDAR_KINDS = ['invite', 'update', 'cancel'] as const
const REPLIES = ['accepted', 'declined', 'tentative'] as const

function textOf(item: NotificationItem, t: Translator): string {
  const { details } = item
  if (item.app === 'account' && item.kind === 'new_device') {
    return t('notices.newDevice', { device: deviceLabel(t, details.userAgent ?? '') ?? t('sessions.unknownDevice'), ip: details.address ?? '' })
  }
  if (item.app === 'files' && item.kind === 'shared') return t('shell.notifications.files.shared', { by: details.by ?? '', name: details.name ?? '' })
  if (item.app === 'chat' && item.kind === 'call') return t('shell.notifications.chat.call', { from: details.from ?? '' })
  if (item.app === 'mail' && item.kind === 'received') return t('shell.notifications.mail.received', { from: details.from ?? '', subject: details.subject ?? '' })
  if (item.app === 'calendar') {
    const params = { who: details.who ?? '—', title: details.title ?? '' }
    const plain = CALENDAR_KINDS.find((kind) => kind === item.kind)
    if (plain) return t(`shell.notifications.calendar.${plain}`, params)
    const reply = REPLIES.find((status) => item.kind === 'reply' && status === details.status)
    if (reply) return t(`shell.notifications.calendar.reply${reply}`, params)
  }
  return item.title
}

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
  const [open, setOpen] = useState(false)
  return (
    <Popover open={open} onOpenChange={setOpen} align="end" size="panel" padding="none" label={t('shell.notifications')} trigger={<IconButton icon={BellIcon} label={label} dot={unread > 0} />}>
      <NotificationList close={() => setOpen(false)} />
    </Popover>
  )
}

export function NotificationList({ close }: { close: () => void }) {
  const t = useT()
  const format = useFormat()
  const installed = useInstalledApps()
  const { unread } = useUnread()
  const items = usePage().props.notifications?.items ?? []
  const mark = async (body: { id?: string; app?: string }) => {
    try {
      await call<null>('post', '/notifications/read', body)
      router.reload({ only: ['notifications'] })
    } catch {
      notifyError(t('error.generic'))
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
                        if (!item.read) void call<null>('post', '/notifications/read', { id: item.id })
                      }}
                      className={cn('flex gap-3 px-3 py-2 text-sm text-foreground no-underline outline-none hover:bg-sidebar focus-visible:bg-accent', item.read && 'text-muted-foreground')}
                    >
                      <span className="min-w-0 flex-1">
                        <span className="block text-sm wrap-anywhere">{textOf(item, t)}</span>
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
