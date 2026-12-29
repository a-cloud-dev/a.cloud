import { randomBytes } from 'node:crypto'
import type { DeviceStoreApp, DeviceStoresView } from '../js/types/api.ts'
import type { Session } from './pages.ts'

const INSTALLED = 1_760_000_000

const ended = new Set<string>()
const apps = new Map<string, DeviceStoreApp>()
const before = new Set<string>()
let asked = 0

export function resetDevice(): void {
  ended.clear()
  before.clear()
  apps.clear()
  asked = 0
}

export function signInHere(session: Session, person: number | null): void {
  if (session.signIn && person === null) ended.add(session.signIn)
  session.userId = person
  session.signIn = person === null ? null : randomBytes(32).toString('hex')
}

const strings = (value: unknown): string[] => (Array.isArray(value) ? value.map(String) : [])

export function deviceStores(session: Session, body: Record<string, unknown>): DeviceStoresView {
  asked += 1
  const isSignedIn = session.userId !== null && session.signIn
  return {
    signIn: isSignedIn ? { person: session.userId ?? 0, mark: session.signIn ?? '' } : null,
    ended: strings(body.signIns).filter((mark) => ended.has(mark)),
    apps: isSignedIn ? Object.fromEntries(strings(body.apps).map((app) => [app, apps.get(app) ?? { reach: 'open', installed: INSTALLED }])) : {},
  }
}

export function steerDevice(query: URLSearchParams, sessions: Map<string, Session>): object {
  const app = query.get('app')
  if (app) {
    const is = query.get('is')
    const states: Record<string, DeviceStoreApp> = { gone: { reach: 'gone', installed: null }, off: { reach: 'off', installed: INSTALLED }, denied: { reach: 'denied', installed: INSTALLED }, anew: { reach: 'open', installed: INSTALLED + 1 }, open: { reach: 'open', installed: INSTALLED } }
    apps.set(app, states[is ?? 'open'] ?? { reach: 'open', installed: INSTALLED })
  }
  const session = query.get('session')
  if (session === 'endBefore') before.forEach((mark) => ended.add(mark))
  if (session === 'ended') sessions.forEach(({ signIn }) => signIn && ended.add(signIn))
  if (session === 'ended' || session === 'ranOut') {
    sessions.forEach((one) => {
      if (one.signIn) before.add(one.signIn)
      Object.assign(one, { userId: null, signIn: null })
    })
  }
  return { asked }
}
