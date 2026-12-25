import { Plugin, PluginKey, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import type { Rect } from '../../Popover'
import { createStore } from '../../store'

type TriggerKind = 'slash' | 'mention' | 'issue' | 'page'

type Found = { kind: TriggerKind; from: number; to: number; query: string }

export type Trigger = Found & { rect: Rect }

type TriggerSnapshot = { trigger: Trigger | null; active: number }

type Offer = { count: number; pick: (index: number) => void }

const IDLE: TriggerSnapshot = { trigger: null, active: 0 }

export class TriggerStore {
  private readonly shown = createStore(IDLE)
  private offered: Offer = { count: 0, pick: () => undefined }
  private dismissed: number | null = null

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

  offer(offered: Offer): void {
    this.offered = offered
  }

  setActive(active: number): void {
    if (active !== this.get().active) this.shown.set({ ...this.get(), active })
  }

  key(event: KeyboardEvent): boolean {
    const { trigger } = this.get()
    const { count, pick } = this.offered
    if (!trigger || count === 0) return false
    const active = Math.min(this.get().active, count - 1)
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      const step = event.key === 'ArrowDown' ? 1 : -1
      this.setActive((active + step + count) % count)
      return true
    }
    if (event.key === 'Enter' || event.key === 'Tab') {
      pick(active)
      return true
    }
    return false
  }
}

const KINDS: Partial<Record<string, TriggerKind>> = { '/': 'slash', '@': 'mention', '#': 'issue', '[[': 'page' }

const PATTERN = /(?:^|[\s(])(\/|@|#|\[\[)([^\s/@#[\]\uFFFC]{0,40})$/

export function detect(state: EditorState): Found | null {
  const { selection } = state
  if (!selection.empty) return null
  const { $from } = selection
  if (!$from.parent.isTextblock || $from.parent.type.name === 'codeBlock') return null
  const before = $from.parent.textBetween(0, $from.parentOffset, undefined, '\uFFFC')
  const match = PATTERN.exec(before)
  if (!match) return null
  const mark = match[1] ?? ''
  const query = match[2] ?? ''
  const length = mark.length + query.length
  const kind = KINDS[mark]
  return kind === undefined ? null : { kind, from: $from.pos - length, to: $from.pos, query }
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
