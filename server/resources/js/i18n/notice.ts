import { deviceLabel } from './device'
import type { Locale, Translator } from './index'

type Details = { [key in string]?: string }

export const OWN_PASSWORD = 'app_password_needed'

const withdrawal = (locale: Locale, details: Details) => ({ name: details.name ?? '', version: details.version ?? '', reason: details[locale] ?? details.en ?? '' })

export function noticeText(t: Translator, locale: Locale, kind: string, details: Details): string | null {
  switch (kind) {
    case 'new_device':
      return t('notices.newDevice', { device: deviceLabel(t, details.userAgent ?? '') ?? t('sessions.unknownDevice'), ip: details.address ?? '' })
    case 'codes_guessed':
      return t('notices.codesGuessed')
    case OWN_PASSWORD:
      return t('notices.ownPassword', { app: details[locale] ?? details.app ?? '' })
    case 'app_stopped':
      return t('notices.appStopped', withdrawal(locale, details)).trim()
    case 'app_withdrawn':
      return t('notices.appWithdrawn', withdrawal(locale, details)).trim()
    case 'registry_silent':
      return t('notices.registrySilent', { name: details.name ?? '' })
    case 'registry_date':
      return t('notices.registryDate', { name: details.name ?? '' })
    case 'author_changed':
      return t('notices.authorChanged', { name: details.name ?? '' })
    case 'author_disputed':
      return t('notices.authorDisputed', { name: details.name ?? '', registry: details.registry ?? '' })
    case 'author_question':
      return t('notices.authorQuestion', { name: details.name ?? '', registry: details.registry ?? '' })
    default:
      return null
  }
}
