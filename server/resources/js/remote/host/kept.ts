import type { Tree } from '@a-cloud/ui/check'
import { createStore, useStore } from '@/store'
import type { Session } from './session.ts'

export type Held = { session: Session; owner: number | undefined; isHere: boolean }
export type KeptWindow = { id: number; title: string; to: string; unsaved: boolean; closes: number | undefined }

const AWAY_WINDOWS = 3
const SILENCE_MS = 60_000

const held = createStore<readonly Held[]>([])
let silentSince: number | null = null

const set = (next: readonly Held[]): void => {
  if (next.every(({ isHere }) => isHere)) silentSince = null
  next.forEach(({ session, isHere }) => session.stay(!isHere))
  held.set(next)
}

export const unsavedIn = (tree: Tree): boolean => [...tree.nodes.values()].some((node) => node.type === 'DockWindow' && node.props.unsaved === true)

export function windowIds(tree: Tree): number[] {
  const windows = tree.roots.map((id) => tree.nodes.get(id)).find((node) => node?.type === 'Windows')
  return (windows?.children ?? []).filter((child) => typeof child === 'number')
}

export function keptWindow(tree: Tree): KeptWindow | undefined {
  for (const node of tree.nodes.values()) {
    if (node.type !== 'DockWindow' || node.props.keep === undefined) continue
    const closes = node.events.includes('close') ? node.id : undefined
    return { id: node.id, title: node.props.title, to: node.props.keep.to, unsaved: unsavedIn(tree), closes }
  }
  return undefined
}

export const heldNow = held.get

export const useHeld = (): readonly Held[] => useStore(held)

export function hold(session: Session, owner: number | undefined): void {
  const entry = { session, owner, isHere: true }
  const at = heldNow().findIndex((other) => other.session.plugin.id === session.plugin.id)
  set(at < 0 ? [...heldNow(), entry] : heldNow().map((other, index) => (index === at ? entry : other)))
}

export function drop(session: Session): void {
  if (!heldNow().some((entry) => entry.session === session)) return
  set(heldNow().filter((entry) => entry.session !== session))
  session.close()
}

export function leave(session: Session): void {
  const tree = session.state().tree
  if (!unsavedIn(tree) && !keptWindow(tree)) return drop(session)
  set(heldNow().map((entry) => (entry.session === session ? { ...entry, isHere: false } : entry)))
  const running = heldNow().filter((entry) => !entry.isHere && !unsavedIn(entry.session.state().tree))
  running.slice(0, -AWAY_WINDOWS).forEach((entry) => drop(entry.session))
}

export function forget(of: (entry: Held) => boolean = () => true): void {
  heldNow().filter(of).forEach((entry) => drop(entry.session))
}

type Standing = { me?: { id?: number } | null; installedApps?: readonly { id: string }[] }

export function heard({ me, installedApps }: Standing): void {
  if (me === null) return forget()
  const person = me?.id
  forget(({ owner }) => person !== undefined && owner !== undefined && person !== owner)
  if (!installedApps?.length) return
  silentSince = null
  forget(({ session }) => !installedApps.some((app) => app.id === session.plugin.id))
}

export function asked(): void {
  silentSince ??= Date.now()
}

export function answered(): void {
  if (silentSince !== null && Date.now() - silentSince >= SILENCE_MS) forget(({ isHere }) => !isHere)
}
