import { goOutside } from '@/ui/hooks/outside'
import { isOutside } from '@a-cloud/ui/outside'
import type { Session } from './session.ts'

export function followLink(session: Session, href: string) {
  if (isOutside(href)) goOutside(href)
  else session.follow(href)
}

export function linkOf(session: Session, to: string | undefined): string | null {
  if (to === undefined) return null
  return isOutside(to) ? to : session.link(to)
}
