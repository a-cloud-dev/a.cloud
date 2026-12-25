import { useSyncExternalStore } from 'react'
import { SuggestMenu } from '../../SuggestMenu'
import { useAsyncResult } from '../../hooks/useAsyncResult'
import { insertMention, insertPageLink, removeRange } from '../blocks/blocks'
import { insertText } from '../commands/insert'
import { toggleList } from '../commands/lists'
import { toggle } from '../commands/marks'
import { HEADING_1, HEADING_2, setStyle } from '../commands/styles'
import type { TextEngine } from '../engine/TextEngine'
import type { TriggerStore } from '../plugins/trigger'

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

type Props = { engine: TextEngine; store: TriggerStore; source: Source }

const NOTHING: { key: string; items: readonly Pick[] } = { key: '', items: [] }

export function Suggestions({ engine, store, source }: Props) {
  const { trigger, active } = useSyncExternalStore(store.subscribe, store.get, store.get)
  const key = trigger && trigger.kind !== 'slash' ? `${trigger.kind} ${trigger.query}` : null
  const search = async () => {
    if (trigger?.kind === 'mention') return source.people(trigger.query)
    if (trigger?.kind === 'issue') return source.issues(trigger.query)
    return (await source.pages?.(trigger?.query ?? '')) ?? []
  }
  const found = useAsyncResult(key, async (asked) => ({ key: asked, items: await search() }), NOTHING)
  const commands = COMMANDS.filter(({ id }) => source.commandLabels[id].toLowerCase().includes((trigger?.query ?? '').toLowerCase()))
  const named = commands.map(({ id }) => ({ id, label: source.commandLabels[id] }))
  const items = trigger?.kind === 'slash' ? named : found.key === key ? found.items : []
  const pick = (index: number) => {
    if (!trigger) return
    const command = trigger.kind === 'slash' ? commands[index] : undefined
    const item = trigger.kind === 'slash' ? undefined : found.items[index]
    if (item?.userId !== undefined) engine.exec(insertMention(item.userId, item.text || item.label, trigger))
    else if (item?.href !== undefined) engine.exec(insertPageLink(item.href, item.label, trigger))
    else {
      engine.exec(removeRange(trigger.from, trigger.to))
      if (item) engine.exec(insertText(`${item.text} `))
      command?.run(engine)
    }
  }
  store.offer({ count: items.length, pick })
  return <SuggestMenu open={items.length > 0} rect={trigger?.rect ?? null} label={source.list} items={items.map(({ id, label }) => ({ id, label }))} active={Math.min(active, Math.max(0, items.length - 1))} emptyText="" onPick={pick} onHover={(index) => store.setActive(index)} onClose={() => store.dismiss()} />
}
