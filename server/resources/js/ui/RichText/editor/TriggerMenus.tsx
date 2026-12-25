import { useEffect, useEffectEvent, useSyncExternalStore } from 'react'
import { BlocksIcon, FileTextIcon, UserIcon } from 'lucide-react'
import { SuggestMenu, type Suggestion } from '../../SuggestMenu'
import { useAsyncResult } from '../../hooks/useAsyncResult'
import { insertAppBlock, insertMention, insertPageLink, removeRange } from '../blocks/blocks'
import type { TextEngine } from '../engine/TextEngine'
import { useLabels } from '../labels'
import type { AppBlock } from '../plugins/appBlocks'
import type { TriggerStore } from '../plugins/trigger'
import type { PageHit, PersonHit, RichSources } from './hits'
import { matches, offered, runSlash, type SlashActions } from './slash'

const LONGEST = 8
const NO_PEOPLE: readonly PersonHit[] = []
const NO_PAGES: readonly PageHit[] = []

export type MentionFeed = { hits: readonly PersonHit[]; onSearch?: (query: string) => void }

type Props = { engine: TextEngine; store: TriggerStore; actions: SlashActions; sources: Partial<RichSources>; feed?: MentionFeed; blocks?: readonly AppBlock[] }

function fromFeed({ hits, onSearch }: MentionFeed, query: string): readonly PersonHit[] {
  const needle = query.toLowerCase()
  const found = onSearch ? hits : hits.filter((person) => person.name.toLowerCase().includes(needle))
  return found.slice(0, LONGEST)
}

export function TriggerMenus({ engine, store, actions, sources, feed, blocks = [] }: Props) {
  const t = useLabels()
  const { trigger, active } = useSyncExternalStore(store.subscribe, store.get, store.get)
  const kind = trigger && trigger.kind !== 'issue' ? trigger.kind : null
  const query = trigger?.query ?? ''
  const found = useAsyncResult(kind === 'mention' && sources.people ? query : null, async (q) => (await sources.people?.(q)) ?? NO_PEOPLE, NO_PEOPLE)
  const pages = useAsyncResult(kind === 'page' && sources.pages ? query : null, async (q) => (await sources.pages?.(q)) ?? NO_PAGES, NO_PAGES)
  const searchPeople = useEffectEvent((wanted: string) => feed?.onSearch?.(wanted))
  useEffect(() => {
    if (kind === 'mention') searchPeople(query)
  }, [kind, query])
  const people = feed ? fromFeed(feed, query) : found
  const needle = query.trim().toLowerCase()
  const later = (label: string) => Number(needle !== '' && !label.toLowerCase().startsWith(needle))
  const slash = offered(actions)
    .filter((item) => matches(item, t(item.label), query))
    .sort((left, right) => later(t(left.label)) - later(t(right.label)))
  const own = blocks.filter((block) => block.offered !== false && block.label.toLowerCase().includes(needle))
  const suggestions: Record<'slash' | 'mention' | 'page', () => readonly Suggestion[]> = {
    slash: () => [
      ...slash.map((item) => ({ id: item.id, label: t(item.label), description: t(item.hint), icon: item.icon, group: t(item.group) })),
      ...own.map((block) => ({ id: `block:${block.key}`, label: block.label, icon: BlocksIcon, group: t('group.blocks') })),
    ],
    mention: () => people.map((person) => ({ id: String(person.id), label: person.name, icon: UserIcon })),
    page: () => pages.map((page) => ({ id: page.id, label: `${page.emoji ? `${page.emoji} ` : ''}${page.title}`, description: page.detail, icon: FileTextIcon })),
  }
  const items = kind ? suggestions[kind]() : []
  const pick = (index: number) => {
    if (!trigger) return
    const range = { from: trigger.from, to: trigger.to }
    const item = kind === 'slash' ? slash[index] : undefined
    const block = kind === 'slash' ? own[index - slash.length] : undefined
    const person = kind === 'mention' ? people[index] : undefined
    const page = kind === 'page' ? pages[index] : undefined
    if (item) runSlash(engine, item, range, actions)
    if (block) {
      engine.exec(removeRange(range.from, range.to))
      engine.exec(insertAppBlock(block.key))
    }
    if (person) engine.exec(insertMention(person.id, person.name, range))
    if (page) engine.exec(insertPageLink(page.href, page.title, range))
  }
  const shown = kind === 'slash' || (kind === 'mention' && actions.mention !== undefined) || (kind === 'page' && actions.page !== undefined)
  store.offer({ count: items.length, pick })
  const name = kind ?? 'slash'
  return <SuggestMenu open={shown} rect={trigger?.rect ?? null} label={t(`${name}.label`)} items={items} active={Math.min(active, Math.max(0, items.length - 1))} emptyText={t(`${name}.empty`)} onPick={pick} onHover={(index) => store.setActive(index)} onClose={() => store.dismiss()} />
}
