import { translatorFor } from '@/i18n'
import { getLocale } from '@/i18n/locale'
import { dismissSnackbar, notify } from '@/ui/dom/snackbar'
import { later } from '@/ui/timers'
import { FILE_QUIET_MS } from '../limits.ts'

const NOTICE = 'plugin-file'

export function sayFileIsMade(): () => void {
  let isSaid = false
  const cancel = later(() => {
    isSaid = true
    notify(translatorFor(getLocale())('plugin.file.made'), { id: NOTICE, durationMs: Infinity })
  }, FILE_QUIET_MS)
  return () => {
    cancel()
    if (isSaid) dismissSnackbar(NOTICE)
  }
}
