import type { Tree } from '@a-cloud/ui/check'
import { isWriting } from '@/ui/hooks/writing'
import type { Session } from './session.ts'
import { holdsWords, isTelling } from './words.ts'

export type Held = { session: Session; owner: number | undefined; isHere: boolean }
export type KeptWindow = { title: string; to: string; unsaved: boolean; closes: number | undefined }

const AWAY_WINDOWS = 3
const SILENCE_MS = 60_000

let held: readonly Held[] = []
const listeners = new Set<() => void>()
let silentSince: number | null = null

const set = (next: readonly Held[]): void => {
  held = next
  if (held.every(({ isHere }) => isHere)) silentSince = null
  held.forEach(({ session, isHere }) => session.stay(!isHere))
  listeners.forEach((listener) => listener())
}

export const unsavedIn = (tree: Tree): boolean => [...tree.nodes.values()].some((node) => node.type === 'DockWindow' && node.props.unsaved === true)

const isUnsaved = (tree: Tree): boolean => unsavedIn(tree) || [...tree.nodes.values()].some((node) => node.type === 'Page' && node.props.unsaved === true)

const sharesText = (tree: Tree): boolean => [...tree.nodes.values()].some((node) => node.type === 'RichText' && node.props.session !== undefined)

export const holdsWork = (session: Session): boolean => isUnsaved(session.state().tree) || holdsWords(session) || isTelling(session) || (isWriting() && !sharesText(session.state().tree))

export function windowIds(tree: Tree): number[] {
  const windows = tree.roots.map((id) => tree.nodes.get(id)).find((node) => node?.type === 'Windows')
  return (windows?.children ?? []).filter((child) => typeof child === 'number')
}

export function keptWindow(tree: Tree): KeptWindow | undefined {
  for (const node of tree.nodes.values()) {
    if (node.type !== 'DockWindow' || node.props.keep === undefined) continue
    const closes = node.events.includes('close') ? node.id : undefined
    return { title: node.props.title, to: node.props.keep.to, unsaved: unsavedIn(tree), closes }
  }
  return undefined
}

export const heldNow = (): readonly Held[] => held

export const subscribeKept = (listener: () => void) => {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

export function hold(session: Session, owner: number | undefined): void {
  const entry = { session, owner, isHere: true }
  const at = held.findIndex((other) => other.session.plugin.id === session.plugin.id)
  set(at < 0 ? [...held, entry] : held.map((other, index) => (index === at ? entry : other)))
}

export function drop(session: Session): void {
  if (!held.some((entry) => entry.session === session)) return
  set(held.filter((entry) => entry.session !== session))
  session.close()
}

export function leave(session: Session): void {
  const tree = session.state().tree
  if (!unsavedIn(tree) && !keptWindow(tree)) return drop(session)
  set(held.map((entry) => (entry.session === session ? { ...entry, isHere: false } : entry)))
  const running = held.filter((entry) => !entry.isHere && !unsavedIn(entry.session.state().tree))
  running.slice(0, -AWAY_WINDOWS).forEach((entry) => drop(entry.session))
}

export function forget(of: (entry: Held) => boolean = () => true): void {
  held.filter(of).forEach((entry) => drop(entry.session))
}

export type Standing = { me?: { id?: number } | null; installedApps?: readonly { id: string }[] }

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
