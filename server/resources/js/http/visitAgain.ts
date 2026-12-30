import { router } from '@inertiajs/react'
import type { VisitOptions } from '@inertiajs/core'

export function visitAgain({ url, ...visit }: VisitOptions & { url: URL }): void {
  router.flushAll()
  const afresh = { ...visit, id: undefined, cancelled: undefined, completed: undefined, interrupted: undefined }
  router.visit(url, afresh)
}
