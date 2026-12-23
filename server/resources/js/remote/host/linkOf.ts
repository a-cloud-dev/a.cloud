import { isOutside } from '@/ui/OutsideLink'
import type { Session } from './session.ts'

export function linkOf(session: Session, to: string | undefined): string | null {
  if (to === undefined) return null
  return isOutside(to) ? to : session.link(to)
}
