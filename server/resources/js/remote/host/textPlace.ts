import { tNow } from '@/i18n'
import { ASSISTANT, FILES } from '@/ui/dom/crossing'
import type { Giver } from './carried.ts'

export const isInFiles = (pathname: string): boolean => /^\/files(\/|$)/.test(pathname)

export function textPlace(from: string, address: string): Giver | null {
  if (from === ASSISTANT) return { app: null, name: tNow('shell.ai.title'), icon: 'bolt', address }
  return from === FILES ? { app: null, name: tNow('app.files'), icon: 'folder', address } : null
}
