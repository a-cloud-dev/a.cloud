import '../css/app.css'
import '@/ui/hooks/csp'
import { createInertiaApp, router } from '@inertiajs/react'
import type { ReactNode } from 'react'
import { loadLocale, tNow, useT } from '@/i18n'
import { getLocale, tellServer } from '@/i18n/locale'
import { FieldLabels } from '@/ui/fieldLabels'
import { NavWords } from '@/ui/navStrip'
import { SnackbarHost } from '@/ui/Snackbar'
import { ConfirmHost } from '@/confirmHost'
import { WindowHost } from '@/remote/host/WindowHost'
import { notifyError } from '@/ui/hooks/snackbar'
import { failedVisit } from '@/http/failedVisit'
import { keepFocus } from '@/ui/hooks/keptFocus'
import { sayPages } from '@/ui/hooks/pageSaid'
import { watchBack } from '@/ui/hooks/useBackCloses'
import { watchLoadedPages } from '@/features/files/light'

function Labels({ children }: { children: ReactNode }) {
  const t = useT()
  return (
    <FieldLabels value={{ show: t('field.showPassword'), hide: t('field.hidePassword'), check: (reason, limit) => t(`field.invalid.${reason}`, { limit: limit ?? '' }) }}>
      <NavWords value={{ unread: (label) => t('shell.nav.unread', { label }), more: t('shell.nav.more') }}>{children}</NavWords>
    </FieldLabels>
  )
}

let current = ''
let documentHasMedia = false

router.on('navigate', (event) => {
  current = event.detail.page.component
})

router.on('httpException', (event) => {
  const failed = failedVisit(event.detail.response.status, event.detail.response.headers)
  if (failed === 'page') return
  event.preventDefault()
  if (current === 'Error') return
  notifyError(tNow(failed === 'forbidden' ? 'error.forbidden' : 'error.generic'))
})

router.on('before', (event) => {
  if (documentHasMedia) event.detail.visit.headers['X-Page-Media'] = 'on'
  if (event.detail.visit.method !== 'get') router.flushAll()
})

watchLoadedPages()
router.on('finish', (event) => {
  if (event.detail.visit.method !== 'get') router.flushAll()
})

router.on('networkError', () => notifyError(tNow('error.network')))

tellServer(getLocale())

watchBack()
keepFocus()
sayPages()
void loadLocale(getLocale()).then(() =>
  createInertiaApp({
    progress: false,
    withApp: (app, { page }) => {
      documentHasMedia = page.props.needsMedia === true
      return (
        <>
          <Labels>{app}</Labels>
          <SnackbarHost />
          <ConfirmHost />
          <WindowHost />
        </>
      )
    },
  }),
)
