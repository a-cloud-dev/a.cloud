import '../css/app.css'
import '@/ui/hooks/csp'
import { createInertiaApp, router } from '@inertiajs/react'
import type { ReactNode } from 'react'
import { loadLocale, tNow, useT } from '@/i18n'
import { getLocale, tellServer } from '@/i18n/locale'
import { FieldLabels } from '@/ui/fieldLabels'
import { SnackbarHost } from '@/ui/Snackbar'
import { ConfirmHost } from '@/confirmHost'
import { CallHost } from '@/remote/host/call/CallHost'
import { isCallRunning } from '@/remote/host/call/store'
import { notifyError } from '@/ui/hooks/snackbar'

function Labels({ children }: { children: ReactNode }) {
  const t = useT()
  return <FieldLabels value={{ show: t('field.showPassword'), hide: t('field.hidePassword') }}>{children}</FieldLabels>
}

let current = ''
let documentHasMedia = false

router.on('navigate', (event) => {
  current = event.detail.page.component
})

router.on('httpException', (event) => {
  event.preventDefault()
  if (current === 'Error') return
  notifyError(tNow(event.detail.response.status === 403 ? 'error.forbidden' : 'error.generic'))
})

router.on('before', (event) => {
  if (documentHasMedia) event.detail.visit.headers['X-Page-Media'] = isCallRunning() ? 'kept' : 'on'
  if (event.detail.visit.method !== 'get') router.flushAll()
})

router.on('networkError', () => notifyError(tNow('error.network')))

tellServer(getLocale())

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
          <CallHost />
        </>
      )
    },
  }),
)
