import { router } from '@inertiajs/react'
import { ALL_NUMBERS, CAUGHT_UP, NEW_EDITION } from '@/http/news'

export type OpenApp = { id: string; development?: string | null }

const NUMBERS_FRESH_MS = 30_000

let numbersAskedAt = Date.now()

const answered = () => {
  numbersAskedAt = Date.now()
}

function reloadNumbers(only: string[]): void {
  answered()
  router.reload({ only, onSuccess: answered })
}

const showEdition = () => router.reload({ only: ['data'], preserveErrors: true })

export function reloadForNews(app: string | null, isCounting: boolean, open?: OpenApp): void {
  if (app?.startsWith(NEW_EDITION)) {
    if (app === `${NEW_EDITION}${open?.id}`) showEdition()
    return
  }
  if (app === CAUGHT_UP && open?.development) showEdition()
  if (app === ALL_NUMBERS) return reloadNumbers(['badges'])
  if (app === CAUGHT_UP && isCounting && Date.now() - numbersAskedAt >= NUMBERS_FRESH_MS) return reloadNumbers(['notifications', 'badges'])
  if (app === null || app === CAUGHT_UP) return router.reload({ only: ['notifications'] })
  router.reload({ only: ['badges', 'notifications'], headers: { 'x-acloud-badge': app } })
}
