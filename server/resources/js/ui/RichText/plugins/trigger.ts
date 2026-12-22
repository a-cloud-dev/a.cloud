import { Plugin, PluginKey, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import type { Rect } from '../../Floating'

type TriggerKind = 'slash' | 'mention' | 'page'

export type Trigger = { kind: TriggerKind; from: number; to: number; query: string; rect: Rect }

type TriggerSnapshot = { trigger: Trigger | null; active: number }

const IDLE: TriggerSnapshot = { trigger: null, active: 0 }

type Listener = () => void

export class TriggerStore {
  private snapshot: TriggerSnapshot = IDLE
  private readonly listeners = new Set<Listener>()
  private choose: ((index: number) => void) | null = null
  private dismissed: number | null = null
  private count = 0

  subscribe = (listener: Listener): (() => void) => {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }

  get = (): TriggerSnapshot => this.snapshot

  private set(next: TriggerSnapshot): void {
    this.snapshot = next
    this.listeners.forEach((listener) => listener())
  }

  open(trigger: Trigger | null): void {
    if (trigger && this.dismissed === trigger.from) return
    if (!trigger) {
      this.dismissed = null
      if (this.snapshot.trigger) this.set(IDLE)
      return
    }
    const previous = this.snapshot.trigger
    const same = previous && previous.kind === trigger.kind && previous.from === trigger.from && previous.query === trigger.query
    this.set({ trigger, active: same ? this.snapshot.active : 0 })
  }

  dismiss(): void {
    this.dismissed = this.snapshot.trigger?.from ?? null
    this.set(IDLE)
  }

  setCount(count: number): void {
    this.count = count
  }

  setActive(active: number): void {
    if (active !== this.snapshot.active) this.set({ ...this.snapshot, active })
  }

  onChoose(choose: ((index: number) => void) | null): void {
    this.choose = choose
  }

  key(event: KeyboardEvent): boolean {
    const { trigger } = this.snapshot
    const { count } = this
    const active = Math.min(this.snapshot.active, Math.max(0, count - 1))
    if (!trigger) return false
    if (event.key === 'Escape') {
      this.dismiss()
      return true
    }
    if (count === 0) return false
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      const step = event.key === 'ArrowDown' ? 1 : -1
      this.setActive((active + step + count) % count)
      return true
    }
    if (event.key === 'Enter' || event.key === 'Tab') {
      this.choose?.(active)
      return true
    }
    return false
  }
}

const PATTERN = /(?:^|[\s(])(\/|@|\[\[)([^\s/@[\]]{0,40})$/

function detect(state: EditorState): { kind: TriggerKind; from: number; to: number; query: string } | null {
  const { selection } = state
  if (!selection.empty) return null
  const { $from } = selection
  if (!$from.parent.isTextblock || $from.parent.type.name === 'codeBlock') return null
  const before = $from.parent.textBetween(0, $from.parentOffset, undefined, '\u0000')
  const match = PATTERN.exec(before)
  if (!match) return null
  const mark = match[1] ?? ''
  const query = match[2] ?? ''
  const length = mark.length + query.length
  const kind: TriggerKind = mark === '/' ? 'slash' : mark === '@' ? 'mention' : 'page'
  return { kind, from: $from.pos - length, to: $from.pos, query }
}

function rectAt(view: EditorView, pos: number): Rect {
  const box = view.coordsAtPos(pos)
  return { left: box.left, top: box.top, width: 1, height: box.bottom - box.top }
}

const triggerKey = new PluginKey('richTrigger')

export function triggerPlugin(store: TriggerStore): Plugin {
  return new Plugin({
    key: triggerKey,
    props: { handleKeyDown: (_view, event) => store.key(event) },
    view: () => ({
      update: (view) => {
        const found = view.editable ? detect(view.state) : null
        store.open(found ? { ...found, rect: rectAt(view, found.to) } : null)
      },
      destroy: () => store.open(null),
    }),
  })
}
