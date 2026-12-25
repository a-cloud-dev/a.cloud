import { router } from '@inertiajs/react'
import { holdsWork } from './renewal.ts'
import type { Session } from './session.ts'

export function leadToSignIn(session: Session): boolean {
  if (holdsWork(session)) return false
  router.reload()
  return true
}
