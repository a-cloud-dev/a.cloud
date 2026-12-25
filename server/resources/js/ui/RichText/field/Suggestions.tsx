import { useEffect, useEffectEvent, useState, useSyncExternalStore, type ReactNode } from 'react'
import { SuggestMenu } from '../../SuggestMenu'
import type { Rect } from '../../Popover'
import { insertMention, insertPageLink } from '../blocks/blocks'
import { insertText } from '../commands/insert'
import { toggleList } from '../commands/lists'
import { toggle } from '../commands/marks'
import { HEADING_1, HEADING_2, setStyle } from '../commands/styles'
import type { TextEngine } from '../engine/TextEngine'
import { triggerKey, triggerOf } from './triggers'

type Pick = { id: string; label: string; text: string; userId?: number; href?: string }

export type Source = {
  commandLabels: Record<'h1' | 'h2' | 'bullets' | 'numbers' | 'checks' | 'bold' | 'mention' | 'issue', string>
  list: string
  people: (query: string) => Promise<readonly Pick[]>
  issues: (query: string) => Promise<readonly Pick[]>
  pages?: (query: string) => Promise<readonly Pick[]>
}

type Command = { id: keyof Source['commandLabels']; run: (engine: TextEngine) => void }

const COMMANDS: readonly Command[] = [
  { id: 'h1', run: (e) => e.exec(setStyle(HEADING_1, e.resolver)) },
  { id: 'h2', run: (e) => e.exec(setStyle(HEADING_2, e.resolver)) },
  { id: 'bullets', run: (e) => e.exec(toggleList('bullet')) },
  { id: 'numbers', run: (e) => e.exec(toggleList('ordered')) },
  { id: 'checks', run: (e) => e.exec(toggleList('check')) },
  { id: 'bold', run: (e) => e.exec(toggle('bold')) },
  { id: 'mention', run: (e) => e.exec(insertText('@')) },
  { id: 'issue', run: (e) => e.exec(insertText('#')) },
]

function caretRect(engine: TextEngine): Rect | null {
  const view = engine.getView()
  if (!view) return null
  const caret = view.coordsAtPos(view.state.selection.from)
  return { left: caret.left, top: caret.top, width: 1, height: caret.bottom - caret.top }
}

export function Suggestions({ engine, source, children }: { engine: TextEngine; source: Source; children: ReactNode }) {
  const key = useSyncExternalStore(engine.subscribe, () => triggerKey(engine.getState()), () => '')
  const [box, setBox] = useState<{ loaded: { key: string; items: readonly Pick[] }; chosen: { key: string; index: number } }>({ loaded: { key: '', items: [] }, chosen: { key: '', index: 0 } })
  const { loaded, chosen } = box
  const trigger = triggerOf(engine.getState())
  const load = useEffectEvent(() => {
    const current = triggerOf(engine.getState())
    if (!current || current.char === '/') return
    const find = current.char === '@' ? source.people : current.char === '#' ? source.issues : source.pages
    void find?.(current.query).then((items) => setBox((state) => ({ ...state, loaded: { key, items } })))
  })
  useEffect(() => load(), [key])
  const commands: readonly Pick[] = COMMANDS.filter((c) => source.commandLabels[c.id].toLowerCase().includes((trigger?.query ?? '').toLowerCase())).map((c) => ({ id: c.id, label: source.commandLabels[c.id], text: '' }))
  const items: readonly Pick[] = !trigger ? [] : trigger.char === '/' ? commands : loaded.key === key ? loaded.items : []
  const active = chosen.key === key ? Math.min(chosen.index, Math.max(0, items.length - 1)) : 0
  const pick = (index: number) => {
    const item = items[index]
    if (!item || !trigger) return
    const end = engine.getState().selection.from
    const start = end - trigger.query.length - trigger.char.length
    engine.exec((state, dispatch) => {
      dispatch?.(state.tr.delete(start, end))
      return true
    })
    const command = COMMANDS.find((c) => c.id === item.id)
    if (trigger.char === '/' && command) command.run(engine)
    else if (item.userId !== undefined) {
      engine.exec(insertMention(item.userId, item.text || item.label, { from: start, to: start }))
      engine.exec(insertText(' '))
    } else if (item.href !== undefined) engine.exec(insertPageLink(item.href, item.label, { from: start, to: start }))
    else engine.exec(insertText(`${item.text} `))
  }
  return (
    <div
      className="relative"
      onKeyDownCapture={(event) => {
        if (items.length === 0) return
        const move = (delta: number) => {
          event.preventDefault()
          event.stopPropagation()
          setBox({ ...box, chosen: { key, index: (active + delta + items.length) % items.length } })
        }
        if (event.key === 'ArrowDown') move(1)
        else if (event.key === 'ArrowUp') move(-1)
        else if (event.key === 'Enter' || event.key === 'Tab') {
          event.preventDefault()
          event.stopPropagation()
          pick(active)
        }
      }}
    >
      {children}
      <SuggestMenu open={items.length > 0} rect={items.length > 0 ? caretRect(engine) : null} label={source.list} items={items.map((item) => ({ id: item.id, label: item.label }))} active={active} emptyText="" onPick={pick} onHover={(index) => setBox({ ...box, chosen: { key, index } })} />
    </div>
  )
}
