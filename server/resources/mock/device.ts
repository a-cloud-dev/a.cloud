import { randomBytes } from 'node:crypto'
import type { DeviceStoreApp, DeviceStoresView } from '../js/types/api.ts'
import type { Session } from './pages.ts'

const IDLE_SECONDS = 30 * 86_400
const INSTALLED = 1_760_000_000

const standing = new Set<string>()
const apps = new Map<string, DeviceStoreApp>()
let asked = 0

export function resetDevice(): void {
  standing.clear()
  apps.clear()
  asked = 0
}

export function signInHere(session: Session, person: number | null): void {
  if (session.signIn) standing.delete(session.signIn)
  session.userId = person
  session.signIn = person === null ? null : randomBytes(32).toString('hex')
  if (session.signIn) standing.add(session.signIn)
}

const strings = (value: unknown): string[] => (Array.isArray(value) ? value.map(String) : [])

export function deviceStores(session: Session, body: Record<string, unknown>): DeviceStoresView {
  asked += 1
  const now = Math.floor(Date.now() / 1000)
  const isSignedIn = session.userId !== null && session.signIn
  return {
    now,
    signIn: isSignedIn ? { person: session.userId ?? 0, mark: session.signIn ?? '', keptUntil: now + IDLE_SECONDS } : null,
    standing: strings(body.signIns).filter((mark) => standing.has(mark)),
    apps: isSignedIn ? Object.fromEntries(strings(body.apps).map((app) => [app, apps.get(app) ?? { reach: 'open', installed: INSTALLED }])) : {},
  }
}

export function steerDevice(query: URLSearchParams, sessions: Map<string, Session>): object {
  const app = query.get('app')
  if (app) {
    const is = query.get('is')
    const states: Record<string, DeviceStoreApp> = { gone: { reach: 'gone', installed: null }, off: { reach: 'off', installed: INSTALLED }, anew: { reach: 'open', installed: INSTALLED + 1 }, open: { reach: 'open', installed: INSTALLED } }
    apps.set(app, states[is ?? 'open'] ?? { reach: 'open', installed: INSTALLED })
  }
  const session = query.get('session')
  if (session === 'ended') standing.clear()
  if (session) sessions.forEach((one) => Object.assign(one, { userId: null, signIn: null }))
  return { asked }
}
