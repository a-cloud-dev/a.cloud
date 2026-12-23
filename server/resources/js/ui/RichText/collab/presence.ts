import * as v from 'valibot'
import { Awareness } from 'y-protocols/awareness'
import type * as Y from 'yjs'
import { later } from '../../timers'
import type { CollabMember } from './room'

const ANNOUNCE_MS = 100
const COLORS = ['#1a73e8', '#d93025', '#188038', '#e37400', '#9334e6', '#007b83', '#c5221f', '#b06000', '#8430ce', '#0b8043']

export type Cursor = { anchor: unknown; head: unknown }

export function colorOf(person: string): string {
  const sum = [...person].reduce((total, letter) => (total * 31 + letter.charCodeAt(0)) >>> 0, 7)
  return COLORS[sum % COLORS.length] ?? '#1a73e8'
}

function numberOf(member: string): number {
  return [...member].reduce((total, letter) => (total * 33 + letter.charCodeAt(0)) >>> 0, 5381)
}

const shown = v.object({ cursor: v.nullish(v.object({ anchor: v.unknown(), head: v.unknown() }), null) })

function read(state: string | null): { cursor: Cursor | null } {
  try {
    const found = v.safeParse(shown, JSON.parse(state ?? '{}'))
    return { cursor: found.success ? found.output.cursor : null }
  } catch {
    return { cursor: null }
  }
}

export class Presence {
  readonly awareness: Awareness
  private isWriter = false
  private cancel: (() => void) | null = null

  constructor(
    doc: Y.Doc,
    private readonly announce: (state: string) => void,
  ) {
    this.awareness = new Awareness(doc)
    this.awareness.on('update', (_: unknown, origin: unknown) => origin === 'local' && this.plan())
  }

  writes(isWriter: boolean): void {
    this.isWriter = isWriter
    this.plan()
  }

  show(members: readonly CollabMember[], self: string): void {
    const states = this.awareness.getStates()
    const local = states.get(this.awareness.clientID)
    states.clear()
    if (local) states.set(this.awareness.clientID, local)
    for (const member of members.filter((other) => other.member !== self)) {
      states.set(numberOf(member.member), { ...read(member.state), user: { name: member.name, color: colorOf(member.person) } })
    }
    this.awareness.emit('change', [{ added: [], updated: [], removed: [] }, 'room'])
  }

  stop(): void {
    this.awareness.destroy()
    this.cancel?.()
    this.cancel = null
  }

  private plan(): void {
    this.cancel ??= later(() => {
      this.cancel = null
      const state = this.awareness.getLocalState()
      this.announce(JSON.stringify({ w: this.isWriter, cursor: state?.['cursor'] ?? null }))
    }, ANNOUNCE_MS)
  }
}
