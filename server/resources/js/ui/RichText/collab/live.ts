import { documentLanguage } from '../../hooks/documentLanguage'
import { followLink } from '../../hooks/followLink'
import { repairDocument } from '../document/repair'
import { RichTextSession } from '../document/session'
import { validateDocument, type Problem } from '../document/validate'
import type { RichTextLabels } from '../labels'
import type { DocNode } from '../model/wire'
import { collabPlugins, seedUpdate } from './plugins'
import { Presence } from './presence'
import type { CollabJoin } from './room'
import { CollabSession } from './session'
import type { SharedEditing } from './shared'

export type LiveSources = {
  join: CollabJoin
  value: () => DocNode | null
  labels: () => RichTextLabels
  onSave: (value: DocNode | null) => void
  onRefused: (problem: Problem) => void
  newName: () => string
}

export type LiveEditor = { presence: Presence; text: RichTextSession }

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
  if (verdict.ok) sources.onSave(verdict.doc)
  else sources.onRefused(verdict.problem)
}

export function createLiveText(sources: LiveSources) {
  let editor: LiveEditor | null = null
  const collab = new CollabSession({
    join: sources.join,
    seed: () => seedOf(sources),
    save: () => {
      if (editor) handOn(sources, editor.text.value())
    },
    newName: sources.newName,
  })
  const open = (): LiveEditor => {
    editor?.presence.stop()
    const presence = new Presence(collab.doc, (state) => collab.announce(state))
    editor = { presence, text: sessionOf(sources, collabPlugins(collab.doc, presence)) }
    return editor
  }
  const stop = () => {
    collab.stop()
    editor?.presence.stop()
  }
  return { collab, open, stop }
}

export type LiveText = ReturnType<typeof createLiveText>
