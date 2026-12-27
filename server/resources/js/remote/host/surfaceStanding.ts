import type { Stood } from '../surface/protocol.ts'
import type { Session } from './session.ts'

const places = new Map<string, { session: Session; stood: Stood }>()

const keyOf = (session: Session, name?: string): string => `${session.plugin.id} ${name}`

export const stands = (session: Session, name: string | undefined, stood: Stood): void => void places.set(keyOf(session, name), { session, stood })

export function stoodBefore(session: Session, name: string): Stood | undefined {
  if (!session.plugin.development) return
  const key = keyOf(session, name)
  const last = places.get(key)
  places.delete(key)
  return last && last.session !== session ? last.stood : {}
}
