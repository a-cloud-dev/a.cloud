import * as Y from 'yjs'
import { documentLanguage } from '../../hooks/documentLanguage'
import { later } from '../../timers'
import { followLink } from '../../hooks/followLink'
import { repairDocument } from '../document/repair'
import { RichTextSession } from '../document/session'
import { isTooLong } from '../document/size'
import { validateDocument, type Problem } from '../document/validate'
import type { RichTextLabels } from '../labels'
import type { DocNode } from '../model/wire'
import { placeIn } from './ownPlace'
import { collabPlugins, contentOf, seedUpdate } from './plugins'
import { Presence } from './presence'
import { comesBackTo, placeLeftIn } from './returning'
import type { CollabJoin } from './room'
import { CollabSession } from './session'
import type { SharedEditing } from './shared'

export type LiveSources = {
  place: string
  join: CollabJoin
  value: () => DocNode | null
  labels: () => RichTextLabels
  onSave: (value: DocNode | null) => void
  onRefused: (problem: Problem) => void
  newName: () => string
}

export type LiveEditor = { presence: Presence; text: RichTextSession; isBack: boolean }

function sessionOf(sources: LiveSources, shared?: SharedEditing): RichTextSession {
  return new RichTextSession({ value: sources.value(), readOnly: shared === undefined, labels: sources.labels(), lang: documentLanguage(), onNavigate: followLink, shared })
}

function seedOf(sources: LiveSources): Uint8Array {
  const doc = sessionOf(sources).rich?.engine.getState().doc
  if (!doc) throw new Error('the document cannot be shown')
  return seedUpdate(doc)
}

function handOn(sources: LiveSources, value: DocNode | null): void {
  if (value === null) return sources.onSave(null)
  const verdict = validateDocument(repairDocument(value))
  if (!verdict.ok) return sources.onRefused(verdict.problem)
  if (!isTooLong(verdict.doc)) sources.onSave(verdict.doc)
}

const written = (value: DocNode | null): string => JSON.stringify(value === null ? null : repairDocument(value))
const withoutNames = (text: string): string => JSON.stringify(JSON.parse(text, (key, part: unknown) => (key === 'id' && typeof part !== 'number' ? undefined : part)))

export function createLiveText(sources: LiveSources) {
  let editor: LiveEditor | null = null
  let toCompare = false
  let told: string | null = null
  let cancel = () => {}
  const read = (shared: Y.Doc): DocNode | null => {
    const schema = editor?.text.rich?.engine.getState().schema
    return editor && schema ? editor.text.value(contentOf(shared, schema)) : null
  }
  const valueNow = () => read(collab.doc)
  const valueOfApp = (): DocNode | null => {
    const shared = new Y.Doc()
    Y.applyUpdate(shared, seedOf(sources))
    return read(shared)
  }
  const tell = () => {
    if (!editor) return
    const value = valueNow()
    const next = written(value)
    if (next === told) return
    told = next
    handOn(sources, value)
  }
  const compare = () => {
    toCompare = true
    if (!editor) return
    cancel()
    cancel = later(() => {
      toCompare = false
      if (editor && withoutNames(written(valueNow())) !== withoutNames(told ?? written(valueOfApp()))) collab.vouch()
    }, 0)
  }
  const collab = new CollabSession({
    place: sources.place,
    join: sources.join,
    seed: () => seedOf(sources),
    save: tell,
    caughtUp: compare,
    newName: sources.newName,
    outdated: () => {
      const engine = editor?.text.rich?.engine
      const place = engine?.getView()?.hasFocus() ? placeIn(engine.getState()) : null
      if (place) comesBackTo(sources.place, place)
    },
  })
  const open = (): LiveEditor => {
    editor?.presence.stop()
    const presence = new Presence(collab.doc, (state) => collab.announce(state))
    const before = placeLeftIn(sources.place)
    editor = { presence, text: sessionOf(sources, collabPlugins(collab.doc, presence, before)), isBack: before !== null }
    if (toCompare) compare()
    return editor
  }
  const flush = async () => {
    const isStored = await collab.flush()
    const value = valueNow()
    return { stored: isStored && !isTooLong(value), value }
  }
  const stop = () => {
    cancel()
    collab.stop()
    editor?.presence.stop()
  }
  return { collab, open, flush, stop }
}

export type LiveText = ReturnType<typeof createLiveText>
