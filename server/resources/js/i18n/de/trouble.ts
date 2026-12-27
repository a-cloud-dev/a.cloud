import type { en as english } from '../en/trouble'

export const de: Record<keyof typeof english, string> = {
  'busy': '{name} ist gerade ausgelastet.',
  'busy.body': 'Bitte versuche es gleich noch einmal.',
  'error.again': 'Erneut versuchen',
  'error.notFound.title': 'Diese Seite wurde nicht gefunden',
  'error.notFound.body': 'Der Link ist vielleicht fehlerhaft oder das Element wurde entfernt.',
  'error.forbidden.title': 'Kein Zugriff',
  'error.generic.title': 'Etwas ist schiefgelaufen',
  'error.unavailable.title': 'Noch nicht verfügbar',
  'error.unavailable.files': 'Dateien auf App-Seiten sind noch nicht verfügbar.',
  'public.gone.title': 'Dieser Link ist abgelaufen oder wurde entfernt',
  'public.gone.body': 'Bitte die Person, die ihn geteilt hat, um einen neuen Link.',
}
