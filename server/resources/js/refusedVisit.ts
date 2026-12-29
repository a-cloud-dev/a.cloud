import { router } from '@inertiajs/react'
import type { VisitOptions } from '@inertiajs/core'
import { loadTexts, tNow } from '@/i18n'
import { dismissSnackbar, notify } from '@/ui/dom/snackbar'
import { nameAt } from '@/http/refused'

export type Underway = VisitOptions & { url: URL }
type Refusal = { status: number; data: unknown }
type Shown = Parameters<typeof nameAt>[1]
type Answer = { url?: string; props?: { error?: { busy?: boolean } } }

const LONG_ENOUGH_TO_READ_MS = 20_000

let told = 0

const answerOf = (data: unknown): Answer => (typeof data === 'object' && data !== null ? data : {})
const pageOf = ({ pathname, search }: URL): string => pathname + search

export function plainVisit(underway: readonly Underway[], address: string | undefined): Underway | undefined {
  const asked = address === undefined ? underway : underway.filter(({ url }) => pageOf(url) === pageOf(new URL(address, url)))
  return asked.every(({ method }) => method === 'get') ? asked.at(-1) : undefined
}

function askAgain({ url, ...visit }: Underway): void {
  router.flushAll()
  const afresh = { ...visit, id: undefined, cancelled: undefined, completed: undefined, interrupted: undefined }
  router.visit(url, afresh)
}

export async function tellRefusal({ status, data }: Refusal, underway: readonly Underway[], shown: Shown): Promise<void> {
  const { url, props } = answerOf(data)
  const visit = status >= 500 ? plainVisit(underway, url) : undefined
  await loadTexts(['trouble'])
  dismissSnackbar(`refused-${told}`)
  told += 1
  notify(props?.error?.busy ? tNow('busy', { name: nameAt(url ?? '', shown) }) : tNow('error.generic'), {
    id: `refused-${told}`,
    tone: 'error',
    durationMs: LONG_ENOUGH_TO_READ_MS,
    action: visit && { label: tNow('error.again'), run: () => askAgain(visit) },
  })
}
