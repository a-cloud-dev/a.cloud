import '../css/app.css'
import '@/ui/dom/csp'
import { createInertiaApp, router, type ResolvedComponent } from '@inertiajs/react'
import type { Page, SharedPageProps } from '@inertiajs/core'
import { resolvePageComponent } from 'laravel-vite-plugin/inertia-helpers'
import { loadLocale, loadTexts, tNow } from '@/i18n'
import { textsOf } from '@/i18n/partsOfPage'
import { getLocale, tellServer } from '@/i18n/locale'
import { onceLoaded } from '@/pageComponents'
import { prepareMenu } from '@/apps/navs'
import { arrival, awaitArrival } from '@/remote/host/carried'
import { arrivedByLink, watchArrivals } from '@/remote/host/arrivals'
import { placeNow } from '@/ui/dom/address'
import { SnackbarHost } from '@/ui/Snackbar'
import { ConfirmHost } from '@/confirmHost'
import { watchSignIn } from '@/remote/host/signInEnded'
import { settledBefore, watchDevice } from '@/remote/host/device/watch'
import { prepareApp, WindowHost } from '@/remote/host/light'
import { notifyError } from '@/ui/dom/snackbar'
import { failedVisit } from '@/http/failedVisit'
import { watchNames } from '@/spokenNames'
import type { Underway } from '@/refusedVisit'
import { noticeSignOut } from '@/http/signedOut'
import { confirmRefusedVisits } from '@/http/confirmVisits'
import { isAddressUnder } from '@/ui/dom/address'
import { keepFocus } from '@/ui/dom/keptFocus'
import { keepScroll } from '@/ui/dom/keptScroll'
import { sayPages } from '@/ui/dom/pageSaid'
import { sheetsSettled } from '@/ui/dom/sheets'
import { watchBack } from '@/ui/hooks/useBackCloses'
import { watchLoadedPages } from '@/features/files/light'
import { whenIdle } from '@/ui/timers'

const pages = import.meta.glob<{ default: ResolvedComponent }>(['./pages/**/*.tsx', '!./pages/**/*.test.tsx'])

const ONCE_DRAWN_MS = 1000
const STANDS_ALONE = /^(auth|public)\/|^(About|Error)$/

const resolvePage = onceLoaded(async (name) => {
  const [page, suite] = await Promise.all([
    resolvePageComponent(`./pages/${name}.tsx`, pages),
    STANDS_ALONE.test(name) ? undefined : import('@/layouts/SuiteLayout'),
    loadTexts([...textsOf(name), ...(isAddressUnder('/admin') ? textsOf('admin/') : [])]),
    name === 'plugins/View' ? prepareApp() : undefined,
    prepareMenu(name),
  ])
  page.default.layout ??= suite?.default
  return page.default
})

const styled = sheetsSettled()

let current: Page<SharedPageProps> | undefined
const underway = new Map<string, Underway>()
let documentHasMedia = false

router.on('navigate', (event) => {
  current = event.detail.page
  underway.clear()
  const person = current.props.me?.timeZone === '' && !STANDS_ALONE.test(current.component) ? String(current.props.me.id) : null
  if (person !== null) whenIdle(() => void import('@/http/firstTimeZone').then((zone) => zone.tellFirstTimeZone(person)), ONCE_DRAWN_MS)
})

router.on('httpException', (event) => {
  const failed = failedVisit(event.detail.response.status, event.detail.response.headers)
  if (failed === 'page') return
  event.preventDefault()
  if (failed === 'signedOut') return noticeSignOut(event.detail.response.status)
  if (!current || current.component === 'Error') return
  if (failed === 'forbidden') return notifyError(tNow('error.forbidden'))
  const [refusal, asked, { props }] = [event.detail.response, [...underway.values()], current]
  import('@/refusedVisit').then(({ tellRefusal }) => tellRefusal(refusal, asked, props)).catch(() => notifyError(tNow('error.generic')))
})

router.on('before', (event) => {
  if (documentHasMedia) event.detail.visit.headers['X-Page-Media'] = 'on'
  if (event.detail.visit.method !== 'get') router.flushAll()
  if (!event.detail.visit.prefetch) underway.set(event.detail.visit.id, event.detail.visit)
})

watchLoadedPages()
router.on('finish', (event) => {
  underway.delete(event.detail.visit.id)
  if (event.detail.visit.method !== 'get') router.flushAll()
})

router.on('networkError', () => notifyError(tNow('error.network')))

tellServer(getLocale())

watchNames()
awaitArrival(placeNow())
watchArrivals()
watchSignIn()
confirmRefusedVisits()
watchDevice()
watchBack()
keepFocus()
keepScroll()
sayPages()
void loadLocale(getLocale()).then(() =>
  createInertiaApp({
    progress: false,
    resolve: (name) => {
      const page = settledBefore(name)?.then(() => resolvePage(name)) ?? resolvePage(name)
      return current ? page : Promise.all([page, styled]).then(([first]) => first)
    },
    withApp: (app, { page }) => {
      documentHasMedia = page.props.needsMedia === true
      if (!arrival()) arrivedByLink(page.props.installedApps)
      return (
        <>
          {app}
          <SnackbarHost />
          <ConfirmHost />
          <WindowHost />
        </>
      )
    },
  }),
)
