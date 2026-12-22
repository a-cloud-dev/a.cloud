import type { MessageKey } from '@/i18n'

export type ErrorCopy = { title: MessageKey; body: MessageKey; home: boolean }

export function errorCopy(status: number, signedIn: boolean, path: string): ErrorCopy {
  if (status === 404 && !signedIn && path.startsWith('/s/')) return { title: 'public.gone.title', body: 'public.gone.body', home: false }
  if (status === 404) return { title: 'error.notFound.title', body: 'error.notFound.body', home: true }
  if (status === 403) return { title: 'error.forbidden.title', body: 'error.forbidden', home: true }
  if (status === 501) return { title: 'error.unavailable.title', body: 'error.unavailable.files', home: true }
  return { title: 'error.generic.title', body: 'error.generic', home: true }
}
