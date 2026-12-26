import { currentTranslator, tNow } from '@/i18n'
import { failureText, saysSignedOut } from '@/i18n/serverErrors'
import { openInTab, shownAddress } from './openTab'
import { notify, notifyError } from './snackbar'

export function notifySignedOut(): void {
  notify(tNow('error.signedOut'), { id: 'signed-out', action: { label: tNow('auth.login.submit'), run: () => openInTab(shownAddress()) } })
}

export function notifyFailure(failure: unknown): void {
  if (!saysSignedOut(failure)) notifyError(failureText(currentTranslator(), failure))
}
