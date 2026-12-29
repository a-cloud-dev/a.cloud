import { deviceLabel } from './device'
import type { Locale, Translator } from './index'

type Details = { [key in string]?: string }

export const OWN_PASSWORD = 'app_password_needed'

export function noticeText(t: Translator, locale: Locale, kind: string, details: Details): string | null {
  switch (kind) {
    case 'new_device':
      return t('notices.newDevice', { device: deviceLabel(t, details.userAgent ?? '') ?? t('sessions.unknownDevice'), ip: details.address ?? '' })
    case 'codes_guessed':
      return t('notices.codesGuessed')
    case OWN_PASSWORD:
      return t('notices.ownPassword', { app: details[locale] ?? details.app ?? '' })
    default:
      return null
  }
}
