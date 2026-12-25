import { Plugin, PluginKey, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import type { Rect } from '../../Popover'
import { createStore } from '../../store'

type TriggerKind = 'slash' | 'mention' | 'page'

export type Trigger = { kind: TriggerKind; from: number; to: number; query: string; rect: Rect }

type TriggerSnapshot = { trigger: Trigger | null; active: number }

const IDLE: TriggerSnapshot = { trigger: null, active: 0 }

export class TriggerStore {
  private readonly shown = createStore(IDLE)
  private choose: ((index: number) => void) | null = null
  private dismissed: number | null = null
  private count = 0

  subscribe = this.shown.subscribe

  get = this.shown.get

  open(trigger: Trigger | null): void {
    if (trigger && this.dismissed === trigger.from) return
    if (!trigger) {
      this.dismissed = null
      if (this.get().trigger) this.shown.set(IDLE)
      return
    }
    const previous = this.get().trigger
    const same = previous && previous.kind === trigger.kind && previous.from === trigger.from && previous.query === trigger.query
    this.shown.set({ trigger, active: same ? this.get().active : 0 })
  }

  dismiss(): void {
    this.dismissed = this.get().trigger?.from ?? null
    this.shown.set(IDLE)
  }

  setCount(count: number): void {
    this.count = count
  }

  setActive(active: number): void {
    if (active !== this.get().active) this.shown.set({ ...this.get(), active })
  }

  onChoose(choose: ((index: number) => void) | null): void {
    this.choose = choose
  }

  key(event: KeyboardEvent): boolean {
    const { trigger } = this.get()
    const { count } = this
    const active = Math.min(this.get().active, Math.max(0, count - 1))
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
