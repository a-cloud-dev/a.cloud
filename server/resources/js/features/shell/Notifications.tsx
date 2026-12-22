import { useState } from 'react'
import { Link, router, usePage } from '@inertiajs/react'
import type { NotificationItem } from '@/types/api'
import { APPS } from '@/apps/registry'
import { useInstalledApps } from '@/apps/installed'
import type { InstalledApp } from '@/types/api'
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
const PROJECT_KINDS = ['assigned', 'mentioned', 'commented', 'changed'] as const

function textOf(item: NotificationItem, t: Translator, when: (seconds: number) => string): string {
  const { details } = item
  if (item.app === 'account' && item.kind === 'new_device') {
    return t('notices.newDevice', { device: deviceLabel(t, details.userAgent ?? '') ?? t('sessions.unknownDevice'), ip: details.address ?? '' })
  }
  if (item.app === 'files' && item.kind === 'shared') return t('shell.notifications.files.shared', { by: details.by ?? '', name: details.name ?? '' })
  if (item.app === 'wiki' && (item.kind === 'comment' || item.kind === 'mention' || item.kind === 'page')) return t(`shell.notifications.wiki.${item.kind}`, { by: details.by ?? '', title: details.title ?? '' })
  if (item.app === 'mail' && item.kind === 'received') return t('shell.notifications.mail.received', { from: details.from ?? '', subject: details.subject ?? '' })
  if (item.app === 'projects') {
    const known = PROJECT_KINDS.find((kind) => kind === item.kind)
    if (known) return t(`shell.notifications.project.${known}`, { actor: details.actor || '—', key: details.key ?? '', summary: details.summary ?? '' })
  }
  if (item.app === 'calendar') {
    const params = { who: details.who ?? '—', title: details.title ?? '' }
    const plain = CALENDAR_KINDS.find((kind) => kind === item.kind)
    if (plain) return t(`shell.notifications.calendar.${plain}`, params)
    if (item.kind === 'reminder' && details.start) return t('shell.notifications.calendar.reminder', { title: params.title, when: when(Number(details.start)) })
    const reply = REPLIES.find((status) => item.kind === 'reply' && status === details.status)
    if (reply) return t(`shell.notifications.calendar.reply${reply}`, params)
  }
  return item.title
}

function groupsOf(items: readonly NotificationItem[]): [string, NotificationItem[]][] {
  return [...items.reduce((found, item) => found.set(item.app, [...(found.get(item.app) ?? []), item]), new Map<string, NotificationItem[]>())]
}

function appLabel(app: string, t: Translator, installed: readonly InstalledApp[]): string {
  const known = APPS.find((entry) => entry.id === app)
  return known ? t(known.label) : (installed.find((entry) => entry.id === app)?.name ?? app)
}

export function Notifications() {
  const t = useT()
  const format = useFormat()
  const installed = useInstalledApps()
  const [open, setOpen] = useState(false)
  const feed = usePage().props.notifications
  const unread = feed?.unread ?? 0
  const items = feed?.items ?? []
  const mark = async (body: { id?: string; app?: string }) => {
    try {
      await call<null>('post', '/notifications/read', body)
      router.reload({ only: ['notifications'] })
    } catch {
      notifyError(t('error.generic'))
    }
  }
  const label = unread > 0 ? t('shell.notifications.unread', { count: unread }) : t('shell.notifications')
  return (
    <Popover
      open={open}
      onOpenChange={setOpen}
      align="end"
      size="panel"
      flush
      label={t('shell.notifications')}
      trigger={<IconButton icon={BellIcon} label={label} dot={unread > 0} />}
    >
        <div className="flex h-row items-center justify-between border-b border-border pr-1 pl-3">
          <h2 className="text-sm font-semibold">{t('shell.notifications')}</h2>
          <div className="flex items-center">
            {unread > 0 ? (
              <Button compact onClick={() => void mark({})}>
                {t('shell.notifications.readAll')}
              </Button>
            ) : null}
            <IconButton small icon={SettingsIcon} label={t('shell.notifications.settings')} onClick={() => { setOpen(false); router.visit('/account/notifications') }} />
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
                          setOpen(false)
                          if (!item.read) void call<null>('post', '/notifications/read', { id: item.id })
                        }}
                        className={cn('flex gap-3 px-3 py-2 text-sm text-foreground no-underline outline-none hover:bg-sidebar focus-visible:bg-accent', item.read && 'text-muted-foreground')}
                      >
                        <span className="min-w-0 flex-1">
                          <span className="block text-sm wrap-anywhere">{textOf(item, t, format.dateTime)}</span>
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
    </Popover>
  )
}
