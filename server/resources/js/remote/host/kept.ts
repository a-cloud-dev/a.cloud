import type { Tree } from '@a-cloud/ui/check'
import type { Session } from './session.ts'

type Kept = ReadonlyMap<Session, number | undefined>

let kept: Kept = new Map()
const listeners = new Set<() => void>()

const set = (next: Kept): void => {
  kept = next
  listeners.forEach((listener) => listener())
}

export const unsavedIn = (tree: Tree): boolean => [...tree.nodes.values()].some((node) => node.type === 'DockWindow' && node.props.unsaved === true)

export const anyKept = (): boolean => kept.size > 0

export const subscribeKept = (listener: () => void) => {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

export const keep = (session: Session, owner: number | undefined): void => set(new Map(kept).set(session, owner))

export function release(session: Session): void {
  if (kept.has(session)) set(new Map([...kept].filter(([held]) => held !== session)))
}

export function forget(of: (owner: number | undefined) => boolean = () => true): void {
  const gone = [...kept].filter(([, owner]) => of(owner))
  if (gone.length === 0) return
  set(new Map([...kept].filter(([, owner]) => !of(owner))))
  gone.forEach(([session]) => session.close())
}
