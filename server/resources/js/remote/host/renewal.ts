import type { Tree } from '@a-cloud/ui/check'
import { isWriting, watchWriting } from '@/ui/hooks/writing'
import type { PluginRef, Session } from './session.ts'
import { holdsWords, subscribeWords } from './words.ts'

const saysUnsaved = (tree: Tree): boolean => [...tree.nodes.values()].some((node) => (node.type === 'Page' || node.type === 'DockWindow') && node.props.unsaved === true)

const isTelling = (session: Session): boolean => session.state().failure === null && (session.sequence() > session.state().ack || session.isBusy())

export const holdsWork = (session: Session): boolean => saysUnsaved(session.state().tree) || holdsWords(session) || isTelling(session) || isWriting()

const isSameEdition = (one: PluginRef, other: PluginRef): boolean => one.digest === other.digest && one.assets === other.assets

export const staysOpen = (session: Session, plugin: PluginRef): boolean => isSameEdition(session.plugin, plugin) || holdsWork(session)

export function subscribeRenewal(session: Session, listener: () => void): () => void {
  const stops = [session.subscribe(listener), subscribeWords(listener), watchWriting(listener)]
  return () => stops.forEach((stop) => stop())
}

const asked = new Set<string>()

export function renewOnce(edition: string, load: () => void): void {
  if (asked.has(edition)) return
  asked.add(edition)
  load()
}
