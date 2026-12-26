import { useT, type MessageKey } from '@/i18n'
import { useAsyncResult } from '../../hooks/useAsyncResult'
import { insertMention, insertPageLink, removeRange } from '../blocks/blocks'
import { insertText } from '../commands/insert'
import { toggleList } from '../commands/lists'
import { toggle } from '../commands/marks'
import { HEADING_1, HEADING_2, setStyle } from '../commands/styles'
import type { TextEngine } from '../engine/TextEngine'
import type { Trigger, TriggerStore } from '../plugins/trigger'
import { TriggerMenu, useTrigger, type Choice } from '../TriggerMenu'

type Pick = { id: string; label: string; text: string; userId?: number; href?: string }

export type Source = {
  people: (query: string) => Promise<readonly Pick[]>
  issues: (query: string) => Promise<readonly Pick[]>
  pages?: (query: string) => Promise<readonly Pick[]>
}

type Command = { id: string; label: MessageKey; run: (engine: TextEngine) => void }

const COMMANDS: readonly Command[] = [
  { id: 'h1', label: 'rt.slash.h1', run: (e) => e.exec(setStyle(HEADING_1, e.resolver)) },
  { id: 'h2', label: 'rt.slash.h2', run: (e) => e.exec(setStyle(HEADING_2, e.resolver)) },
  { id: 'bullets', label: 'rt.slash.bullets', run: (e) => e.exec(toggleList('bullet')) },
  { id: 'numbers', label: 'rt.slash.numbers', run: (e) => e.exec(toggleList('ordered')) },
  { id: 'checks', label: 'rt.slash.todo', run: (e) => e.exec(toggleList('check')) },
  { id: 'bold', label: 'rt.bold', run: (e) => e.exec(toggle('bold')) },
  { id: 'mention', label: 'rt.slash.mention', run: (e) => e.exec(insertText('@')) },
  { id: 'issue', label: 'rt.slash.issue', run: (e) => e.exec(insertText('#')) },
]

type Props = { engine: TextEngine; store: TriggerStore; source: Source }

const NOTHING: { key: string; items: readonly Pick[] } = { key: '', items: [] }

export function Suggestions({ engine, store, source }: Props) {
  const t = useT()
  const { trigger } = useTrigger(store)
  const key = trigger && trigger.kind !== 'slash' ? `${trigger.kind} ${trigger.query}` : null
  const search = async () => {
    if (trigger?.kind === 'mention') return source.people(trigger.query)
    if (trigger?.kind === 'issue') return source.issues(trigger.query)
    return (await source.pages?.(trigger?.query ?? '')) ?? []
  }
  const found = useAsyncResult(key, async (asked) => ({ key: asked, items: await search() }), NOTHING)
  const wanted = (trigger?.query ?? '').toLowerCase()
  const instead = ({ from, to }: Trigger, run: (engine: TextEngine) => void) => {
    engine.exec(removeRange(from, to))
    run(engine)
  }
  const insert = (item: Pick, range: Trigger) => {
    if (item.userId !== undefined) engine.exec(insertMention(item.userId, item.text || item.label, range))
    else if (item.href !== undefined) engine.exec(insertPageLink(item.href, item.label, range))
    else instead(range, () => engine.exec(insertText(`${item.text} `)))
  }
  const commands = COMMANDS.filter(({ label }) => t(label).toLowerCase().includes(wanted)).map(({ id, label, run }): Choice => ({ id, label: t(label), take: (range) => instead(range, run) }))
  const hits = (found.key === key ? found.items : []).map((item): Choice => ({ id: item.id, label: item.label, take: (range) => insert(item, range) }))
  return <TriggerMenu store={store} label={t('rt.slash.label')} choices={trigger?.kind === 'slash' ? commands : hits} />
}
