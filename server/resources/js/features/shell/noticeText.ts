import type { NotificationItem } from '@/types/api'
import type { Translator } from '@/i18n'
import { deviceLabel } from '@/i18n/device'

const CALENDAR_KINDS = ['invite', 'update', 'cancel'] as const
const REPLIES = ['accepted', 'declined', 'tentative'] as const

export function textOf(item: NotificationItem, t: Translator): string {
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
