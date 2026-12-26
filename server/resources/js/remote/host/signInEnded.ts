import { router } from '@inertiajs/react'
import { tNow } from '@/i18n'
import { asksBeforeUnload } from '@/ui/dom/beforeUnload'
import { openInTab, shownAddress } from '@/ui/dom/openTab'
import { dismissSnackbar, notify } from '@/ui/dom/snackbar'
import { holdsTyped, watchTyped } from '@/ui/dom/typed'
import { holdsWork } from './renewal.ts'
import { openSessions } from './session.ts'

const NOTICE = 'signed-out'

let isTold = false

const holdsAnything = (): boolean => holdsTyped() || asksBeforeUnload() || openSessions().some(holdsWork)

function tell(): void {
  if (isTold) return
  isTold = true
  notify(tNow('plugin.signedOut.title'), { id: NOTICE, durationMs: Number.POSITIVE_INFINITY, action: { label: tNow('auth.login.submit'), run: () => openInTab(shownAddress()) } })
}

function signedInAgain(): void {
  if (!isTold) return
  isTold = false
  dismissSnackbar(NOTICE)
}

export function leadToSignIn(): boolean {
  if (holdsAnything()) return false
  router.visit(shownAddress(), { replace: true })
  return true
}

export function signInEnded(): void {
  if (!leadToSignIn()) tell()
}

export function watchSignIn(): () => void {
  const stops = [
    watchTyped(),
    router.on('before', ({ detail: { visit } }) => {
      if (visit.async && visit.method === 'get') visit.headers['X-Page-Reload'] = 'on'
    }),
    router.on('success', signedInAgain),
  ]
  return () => {
    stops.forEach((stop) => stop())
    signedInAgain()
  }
}
