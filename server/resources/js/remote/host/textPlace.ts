import { tNow } from '@/i18n'
import { appOf } from '@/ui/dom/address'
import { ASSISTANT, FILES } from '@/ui/dom/crossing'
import type { Giver } from './carried.ts'

const CLOUD = 'a.cloud'
const SIGNING_IN = /^\/(login|setup|invite|sso)(\/|$)/

export const isInShell = (pathname: string): boolean => appOf(pathname) === null && !SIGNING_IN.test(pathname)

export function shellPlace(address: string): Giver {
  const isInFiles = /^\/files(\/|\?|$)/.test(address)
  return isInFiles ? { app: null, name: tNow('app.files'), icon: 'folder', address } : { app: null, name: CLOUD, icon: 'app', address }
}

export function textPlace(from: string, address: string): Giver | null {
  if (from === ASSISTANT) return { app: null, name: tNow('shell.ai.title'), icon: 'bolt', address }
  return from === FILES ? { app: null, name: tNow('app.files'), icon: 'folder', address } : null
}
