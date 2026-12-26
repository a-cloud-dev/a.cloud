import { useEffect, useEffectEvent } from 'react'
import { BlocksIcon, FileTextIcon, UserIcon } from 'lucide-react'
import { useAsyncResult } from '../../hooks/useAsyncResult'
import { insertAppBlock, insertMention, insertPageLink, removeRange } from '../blocks/blocks'
import type { TextEngine } from '../engine/TextEngine'
import { useT } from '@/i18n'
import type { AppBlock } from '../plugins/appBlocks'
import type { Trigger, TriggerStore } from '../plugins/trigger'
import { TriggerMenu, useTrigger, type Choice } from '../TriggerMenu'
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
  const t = useT()
  const { trigger } = useTrigger(store)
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
  const insertOwn = (key: string, { from, to }: Trigger) => {
    engine.exec(removeRange(from, to))
    engine.exec(insertAppBlock(key))
  }
  const choices: Record<'slash' | 'mention' | 'page', () => readonly Choice[]> = {
    slash: () => [
      ...slash.map((item) => ({ id: item.id, label: t(item.label), description: t(item.hint), icon: item.icon, group: t(item.group), take: (range: Trigger) => runSlash(engine, item, range, actions) })),
      ...own.map((block) => ({ id: `block:${block.key}`, label: block.label, icon: BlocksIcon, group: t('rt.group.blocks'), take: (range: Trigger) => insertOwn(block.key, range) })),
    ],
    mention: () => people.map((person) => ({ id: String(person.id), label: person.name, icon: UserIcon, take: (range) => engine.exec(insertMention(person.id, person.name, range)) })),
    page: () => pages.map((page) => ({ id: page.id, label: `${page.emoji ? `${page.emoji} ` : ''}${page.title}`, description: page.detail, icon: FileTextIcon, take: (range) => engine.exec(insertPageLink(page.href, page.title, range)) })),
  }
  const shown = kind === 'slash' || (kind === 'mention' && actions.mention !== undefined) || (kind === 'page' && actions.page !== undefined)
  return <TriggerMenu store={store} label={t(`rt.${kind ?? 'slash'}.label`)} choices={shown ? choices[kind]() : []} emptyText={shown ? t(`rt.${kind}.empty`) : undefined} />
}
