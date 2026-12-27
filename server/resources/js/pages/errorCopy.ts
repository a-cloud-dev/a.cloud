import type { MessageKey } from '@/i18n'

type ErrorCopy = { title: MessageKey; body: MessageKey; home: boolean; again: boolean }
type Trouble = { status: number; busy?: boolean }

const wayHome = { home: true, again: false }

export function errorCopy({ status, busy }: Trouble, signedIn: boolean, path: string): ErrorCopy {
  if (busy) return { title: 'busy', body: 'busy.body', home: true, again: true }
  if (status === 404 && !signedIn && path.startsWith('/s/')) return { title: 'public.gone.title', body: 'public.gone.body', home: false, again: false }
  if (status === 404) return { title: 'error.notFound.title', body: 'error.notFound.body', ...wayHome }
  if (status === 403) return { title: 'error.forbidden.title', body: 'error.forbidden', ...wayHome }
  if (status === 501) return { title: 'error.unavailable.title', body: 'error.unavailable.files', ...wayHome }
  return { title: 'error.generic.title', body: 'error.generic', home: true, again: status >= 500 }
}
