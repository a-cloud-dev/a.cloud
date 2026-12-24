import type { NotificationItem } from '@/types/api'
import type { Translator } from '@/i18n'
import { deviceLabel } from '@/i18n/device'

export function textOf(item: NotificationItem, t: Translator): string {
  const { details } = item
  if (item.app === 'account' && item.kind === 'new_device') {
    return t('notices.newDevice', { device: deviceLabel(t, details.userAgent ?? '') ?? t('sessions.unknownDevice'), ip: details.address ?? '' })
  }
  if (item.app === 'files' && item.kind === 'shared') return t('shell.notifications.files.shared', { by: details.by ?? '', name: details.name ?? '' })
  if (item.app === 'chat' && item.kind === 'call') return t('shell.notifications.chat.call', { from: details.from ?? '' })
  if (item.app === 'mail' && item.kind === 'received') return t('shell.notifications.mail.received', { from: details.from ?? '', subject: details.subject ?? '' })
  return item.title
}
