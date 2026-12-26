import { currentTranslator, tNow } from '@/i18n'
import { failureText, saysSignedOut, wasDropped } from '@/i18n/serverErrors'
import { openInTab, shownAddress } from './openTab'
import { dismissSnackbar, notify, notifyError } from './snackbar'

const NOTICE = 'signed-out'

export function notifySignedOut(): void {
  notify(tNow('error.signedOut'), { id: NOTICE, durationMs: Number.POSITIVE_INFINITY, action: { label: tNow('auth.login.submit'), run: () => openInTab(shownAddress()) } })
}

export const dismissSignedOut = (): void => dismissSnackbar(NOTICE)

export function notifyFailure(failure: unknown): void {
  if (!saysSignedOut(failure) && !wasDropped(failure)) notifyError(failureText(currentTranslator(), failure))
}
