import { router } from '@inertiajs/react'
import { onSignedOut } from '@/http/signedOut'
import { asksBeforeUnload } from '@/ui/dom/beforeUnload'
import { shownAddress } from '@/ui/dom/openTab'
import { dismissSignedOut, notifySignedOut } from '@/ui/dom/signedOutNotice'
import { holdsTyped, watchTyped } from '@/ui/dom/typed'
import { openSessions } from './openSessions.ts'
import { holdsWork } from './renewal.ts'

const SIGN_IN_PAGES = 'auth/'

const holdsAnything = (): boolean => holdsTyped() || asksBeforeUnload() || openSessions().some(holdsWork)

export function watchSignIn(): () => void {
  let isSignedIn = false
  let reloads = 0
  const stops = [
    watchTyped(),
    router.on('navigate', ({ detail: { page } }) => {
      isSignedIn = page.props.me !== null && !page.component.startsWith(SIGN_IN_PAGES)
    }),
    router.on('before', ({ detail: { visit } }) => {
      if (visit.async && visit.method === 'get') visit.headers['X-Page-Reload'] = `${(reloads += 1)}`
    }),
    router.on('success', dismissSignedOut),
    onSignedOut(() => {
      if (!isSignedIn) return
      if (holdsAnything()) notifySignedOut()
      else router.visit(shownAddress(), { replace: true, preserveState: true, preserveScroll: true })
    }),
  ]
  return () => stops.forEach((stop) => stop())
}
