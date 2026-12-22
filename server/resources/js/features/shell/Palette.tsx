import { useState } from 'react'
import { router, usePage } from '@inertiajs/react'
import type { SearchAnswer } from '@/types/api'
import { useLauncher } from '@/apps/launcher'
import { call } from '@/http/client'
import { withQuery } from '@/http/url'
import { useT } from '@/i18n'
import { CommandPalette, type PaletteGroup, type PaletteItem } from '@/ui/CommandPalette'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import { KIND_ICON, KIND_LABEL, resultsHref } from '@/features/search/light'
import { setAssistantOpen, useAssistantOpen } from './assistantState'
import { creations } from './create'
import { openOverlay, useOverlay } from './overlayState'
import { useRecent } from '@/ui/hooks/recentItems'
import { requestTemplateGallery } from '@/ui/hooks/useTemplateGallery'
import { HistoryIcon, LayoutTemplateIcon, SearchIcon, SparklesIcon } from 'lucide-react'

const EMPTY: SearchAnswer = { files: [], people: [], late: [], groups: [], facets: { kinds: [], people: [], dates: [] }, parsed: [], semantic: false, reranked: false, tookMs: 0, nextCursor: null }
const MIN_QUERY = 2

function matching<T extends { label: string }>(items: T[], query: string): T[] {
  const needle = query.trim().toLowerCase()
  return needle === '' ? items : items.filter((item) => item.label.toLowerCase().includes(needle))
}

export function Palette() {
  const t = useT()
  const { props } = usePage()
  const open = useOverlay() === 'palette'
  const [query, setQuery] = useState('')
  const recent = useRecent()
  const launcher = useLauncher()
  const assistantOpen = useAssistantOpen()
  const text = query.trim()
  const answer = useAsyncResult<SearchAnswer>(text.length >= MIN_QUERY ? text : null, (q, signal) => call<SearchAnswer>('get', withQuery('/search', { q, mode: 'instant' }), undefined, signal), EMPTY, 180)
  const found = text.length >= MIN_QUERY ? answer : EMPTY

  const go = (href: string) => () => router.visit(href)
  const apps: PaletteItem[] = matching(
    launcher.apps.filter((app) => !app.locked).map((app) => ({ id: app.id, label: app.label, icon: app.mark(16), onSelect: go(app.href) })),
    query,
  )
  const createItems: PaletteItem[] = [
    ...creations.map((entry) => ({ id: entry.id, label: `${t('shell.new')}: ${t(entry.label)}`, icon: entry.icon, onSelect: () => entry.run({ t }) })),
    { id: 'templates', label: t('shell.template.title'), icon: LayoutTemplateIcon, onSelect: () => requestTemplateGallery(null) },
    ...(props.aiEnabled === true ? [{ id: 'ai', label: t('shell.ai.open'), icon: SparklesIcon, onSelect: () => setAssistantOpen(!assistantOpen) }] : []),
  ]
  const create = matching(createItems, query)
  const groups: PaletteGroup[] = [
    { id: 'recent', heading: t('shell.palette.recent'), items: text === '' ? recent.slice(0, 5).map((item) => ({ id: item.href, label: item.title, icon: HistoryIcon, onSelect: go(item.href) })) : [] },
    { id: 'all', heading: t('shell.search'), items: text === '' ? [] : [{ id: 'all', label: t('shell.palette.showAll', { q: text }), icon: SearchIcon, onSelect: go(resultsHref(text)) }] },
    ...found.groups.map((group) => ({
      id: group.kind,
      heading: t(KIND_LABEL[group.kind]),
      items: group.hits.map((hit) => ({
        id: String(hit.id),
        label: hit.title,
        icon: KIND_ICON[hit.kind],
        hint: [hit.container, hit.path].filter((part) => part !== null && part !== '').join(' · '),
        onSelect: go(hit.open),
      })),
    })),
    { id: 'create', heading: t('shell.palette.create'), items: create },
    { id: 'go', heading: t('shell.palette.go'), items: apps },
  ].filter((group) => group.items.length > 0)

  return (
    <CommandPalette
      open={open}
      onOpenChange={(next) => {
        openOverlay(next ? 'palette' : null)
        if (!next) setQuery('')
      }}
      title={t('shell.palette.title')}
      placeholder={t('shell.palette.placeholder')}
      empty={t('shell.palette.empty')}
      query={query}
      onQueryChange={setQuery}
      groups={groups}
    />
  )
}
