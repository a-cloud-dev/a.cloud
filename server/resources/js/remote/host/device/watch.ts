import { http, router } from '@inertiajs/react'
import { HttpResponseError } from '@inertiajs/core'
import { DEVICE_SIGN_OUT_MS } from '../../limits.ts'
import { mayHoldStores } from './traces.ts'

const SIGN_OUT = '/logout'
const SIGN_IN_PAGES = 'auth/'

const patiently = (work: Promise<unknown>): Promise<unknown> =>
  Promise.race([work.catch((cause: unknown) => console.warn('the stores on this device', cause)), new Promise((resolve) => AbortSignal.timeout(DEVICE_SIGN_OUT_MS).addEventListener('abort', resolve))])

const settled = () => import('./settling.ts').then(({ settle }) => settle())

export function settledBefore(component: string): Promise<unknown> | undefined {
  return component.startsWith(SIGN_IN_PAGES) && mayHoldStores() ? patiently(settled()) : undefined
}

const hasSignedOut = (cause: Error): boolean => cause instanceof HttpResponseError && cause.url?.endsWith(SIGN_OUT) === true && cause.response.headers['x-inertia-location'] !== undefined

export function watchDevice(): void {
  let person: number | null = null
  router.on('navigate', ({ detail: { page } }) => {
    const next = page.props.me?.id ?? null
    if (next === person) return
    person = next
    if (next !== null && mayHoldStores()) void patiently(settled())
  })
  http.onError(async (cause) => {
    const leaving = person
    if (leaving === null || !hasSignedOut(cause) || !mayHoldStores()) return
    await patiently(import('./settling.ts').then(({ emptyPerson }) => emptyPerson(leaving)))
  })
}
