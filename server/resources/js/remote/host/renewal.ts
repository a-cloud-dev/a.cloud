import type { Tree } from '@a-cloud/ui/check'
import { isWriting, watchWriting } from '@/ui/dom/writing'
import { frameWrittenUntil, subscribeFrameWriting } from '@/ui/dom/frameWriting'
import { later } from '@/ui/timers'
import type { PluginRef, Session } from './session.ts'
import { holdsWords, subscribeWords } from './words.ts'

const saysUnsaved = (tree: Tree): boolean => [...tree.nodes.values()].some((node) => (node.type === 'Page' || node.type === 'DockWindow') && node.props.unsaved === true)

const isTelling = (session: Session): boolean => session.state().failure === null && (session.sequence() > session.state().ack || session.isBusy())

export const LONGEST_WAIT_MS = 10 * 60_000

const newerSince = new WeakMap<Session, number>()

const surfaceHeldUntil = (session: Session): number => Math.min(frameWrittenUntil(session), (newerSince.get(session) ?? performance.now()) + LONGEST_WAIT_MS)

const isWritingInSurface = (session: Session): boolean => performance.now() < surfaceHeldUntil(session)

export const holdsWork = (session: Session): boolean => saysUnsaved(session.state().tree) || holdsWords(session) || isTelling(session) || isWriting() || isWritingInSurface(session)

export const isSameEdition = (one: PluginRef, other: PluginRef): boolean => one.digest === other.digest && one.assets === other.assets && one.development === other.development

export function staysOpen(session: Session, plugin: PluginRef): boolean {
  if (isSameEdition(session.plugin, plugin)) {
    newerSince.delete(session)
    return true
  }
  if (!newerSince.has(session)) newerSince.set(session, performance.now())
  return plugin.development ? isTelling(session) : holdsWork(session)
}

function watchSurfaces(session: Session, over: () => void): () => void {
  const wake = () => later(over, Math.max(0, surfaceHeldUntil(session) - performance.now()) + 1)
  let cancel = isWritingInSurface(session) ? wake() : () => {}
  const stop = subscribeFrameWriting(() => {
    cancel()
    cancel = wake()
  })
  return () => {
    cancel()
    stop()
  }
}

export function subscribeRenewal(session: Session, listener: () => void): () => void {
  const stops = [session.subscribe(listener), subscribeWords(listener), watchWriting(listener), watchSurfaces(session, listener)]
  return () => stops.forEach((stop) => stop())
}

const asked = new Set<string>()

export function renewOnce(edition: string, load: () => void): void {
  if (asked.has(edition)) return
  asked.add(edition)
  load()
}
