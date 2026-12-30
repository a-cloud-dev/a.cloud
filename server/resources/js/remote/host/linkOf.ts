import { goOutside } from '@/ui/dom/outside'
import { isOutside } from '@a-cloud/ui/outside'
import { ownAddress } from '@/ui/dom/address'
import { noteCrossing } from '@/ui/dom/crossing'
import { pageOf } from './path.ts'
import type { Session } from './session.ts'

const IN_APP = /^\/apps\/([a-z][a-z0-9-]{0,63})(?=[/?#]|$)/

export function followLink(session: Session, href: string) {
  const address = (ownAddress(href) === null ? null : linkOf(session, href)) ?? href
  if (isOutside(address)) goOutside(address)
  else session.follow(address)
}

export function linkOf(session: Session, to: string | undefined): string | null {
  if (to === undefined) return null
  const own = ownAddress(to)
  if (own !== null && IN_APP.test(own)) return linkOf(session, withoutApp(session.plugin.id, own))
  if (isOutside(to)) return to
  const other = inOtherApp(session.plugin.id, to)
  if (other === null) return session.link(to)
  noteCrossing(other.split('#', 1)[0] ?? other, session.plugin.id)
  return other
}

function withoutApp(own: string, address: string): string {
  const [start = '', app] = IN_APP.exec(address) ?? []
  if (app !== own) return address
  const rest = address.slice(start.length)
  return rest.startsWith('/') ? rest : `/${rest}`
}

export function inOtherApp(own: string, to: string): string | null {
  const [start = '', app] = IN_APP.exec(to) ?? []
  if (app === undefined || app === own) return null
  const rest = to.slice(start.length)
  return pageOf(app, rest.startsWith('/') ? rest : `/${rest}`)
}
