import type { NotificationItem } from '@/types/api'
import type { Locale, Translator } from '@/i18n'
import { noticeText } from '@/i18n/notice'

export function textOf(item: NotificationItem, t: Translator, locale: Locale): string {
  const { details } = item
  if (item.app === 'account') return noticeText(t, locale, item.kind, details) ?? item.title
  if (item.app === 'files' && item.kind === 'shared') return t('shell.notifications.files.shared', { by: details.by ?? '', name: details.name ?? '' })
  if (item.app === 'chat' && item.kind === 'call') return t('shell.notifications.chat.call', { from: details.from ?? '' })
  if (item.app === 'mail' && item.kind === 'received') return t('shell.notifications.mail.received', { from: details.from ?? '', subject: details.subject ?? '' })
  return item.title
}
