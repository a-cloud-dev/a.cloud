import { router } from '@inertiajs/react'
import { ALL_NUMBERS, CAUGHT_UP } from '@/http/news'

const NUMBERS_FRESH_MS = 30_000

let numbersAskedAt = Date.now()

const answered = () => {
  numbersAskedAt = Date.now()
}

function reloadNumbers(only: string[]): void {
  answered()
  router.reload({ only, onSuccess: answered })
}

export function reloadForNews(app: string | null, isCounting: boolean): void {
  if (app === ALL_NUMBERS) return reloadNumbers(['badges'])
  if (app === CAUGHT_UP && isCounting && Date.now() - numbersAskedAt >= NUMBERS_FRESH_MS) return reloadNumbers(['notifications', 'badges'])
  if (app === null || app === CAUGHT_UP) return router.reload({ only: ['notifications'] })
  router.reload({ only: ['badges', 'notifications'], headers: { 'x-acloud-badge': app } })
}
