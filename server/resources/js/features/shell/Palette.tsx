import { useState } from 'react'
import { router, usePage } from '@inertiajs/react'
import type { SearchAnswer, SearchHit } from '@/types/api'
import { visibleApps } from '@/apps/registry'
import { useInstalledApps } from '@/apps/installed'
import { AppLogo, APP_GLYPHS } from '@/apps/icons'
import { startIn } from '@/features/connect/light'
import { call } from '@/http/client'
import { withQuery } from '@/http/url'
import { useT } from '@/i18n'
import { CommandPalette, type PaletteAction, type PaletteGroup, type PaletteItem } from '@/ui/CommandPalette'
import { accessStateFor } from '@/ui/useAccess'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import { KIND_ICON, KIND_LABEL, resultsHref } from '@/features/search/light'
import { toggleCompanion, toggleCompanionAi, useCompanionLast, useCompanionTab } from './companionState'
import { creations } from './create'
import { openOverlay, useOverlay } from './overlayState'
import { useRecent } from '@/ui/hooks/recentItems'
import { requestTemplateGallery } from '@/ui/hooks/useTemplateGallery'
import { CalendarPlusIcon, HistoryIcon, LayoutTemplateIcon, MailIcon, MessageSquareIcon, PanelRightIcon, SearchIcon, SparklesIcon } from 'lucide-react'

const EMPTY: SearchAnswer = { files: [], people: [], events: [], pages: [], late: [], groups: [], facets: { kinds: [], people: [], dates: [] }, parsed: [], semantic: false, reranked: false, tookMs: 0, nextCursor: null }
const MIN_QUERY = 2

function matching<T extends { label: string }>(items: T[], query: string): T[] {
  const needle = query.trim().toLowerCase()
  return needle === '' ? items : items.filter((item) => item.label.toLowerCase().includes(needle))
}

function hitActions(hit: SearchHit, t: ReturnType<typeof useT>): PaletteAction[] {
  if (hit.kind === 'person' || hit.kind === 'contact') {
    const email = hit.path.includes('@') ? hit.path : undefined
    const person = { name: hit.title, email }
    return [
      { id: 'mail', label: t('connect.mail'), icon: MailIcon, onSelect: () => startIn('mail', { to: [person] }) },
      { id: 'chat', label: t('connect.chat'), icon: MessageSquareIcon, onSelect: () => startIn('chat', { people: [person] }) },
      { id: 'calendar', label: t('connect.meet'), icon: CalendarPlusIcon, onSelect: () => startIn('calendar', { guests: [person] }) },
    ]
  }
  if (hit.kind === 'file') {
    const file = { id: hit.id, name: hit.title, link: hit.open }
    return [
      { id: 'mail', label: t('connect.file.mail'), icon: MailIcon, onSelect: () => startIn('mail', { files: [file] }) },
      { id: 'chat', label: t('connect.file.chat'), icon: MessageSquareIcon, onSelect: () => startIn('chat', { file }) },
    ]
  }
  return []
}

export function Palette() {
  const t = useT()
  const { props, url } = usePage()
  const path = new URL(url, 'http://local').pathname
  const open = useOverlay() === 'palette'
  const [query, setQuery] = useState('')
  const recent = useRecent()
  const installed = useInstalledApps()
  const companionTab = useCompanionTab()
  const companionLast = useCompanionLast()
  const text = query.trim()
  const answer = useAsyncResult<SearchAnswer>(text.length >= MIN_QUERY ? text : null, (q, signal) => call<SearchAnswer>('get', withQuery('/search', { q, mode: 'instant' }), undefined, signal), EMPTY, 180)
  const found = text.length >= MIN_QUERY ? answer : EMPTY

  const go = (href: string) => () => router.visit(href)
  const apps: PaletteItem[] = matching(
    [
      ...visibleApps(props.me?.isAdmin === true, props.calls, props.instance?.disabledApps, props.access)
        .filter((app) => accessStateFor(props.access, app.id).allowed)
        .map((app) => ({ id: app.id, label: t(app.label), icon: APP_GLYPHS[app.id], onSelect: go(app.home) })),
      ...installed.map((app) => ({ id: `plugin:${app.id}`, label: app.name, icon: <AppLogo src={app.logo} size={16} />, onSelect: go(`/apps/${app.id}`) })),
    ],
    query,
  )
  const disabled = props.instance?.disabledApps ?? []
  const createItems: PaletteItem[] = [
    ...creations(props.calls, disabled).map((entry) => ({ id: entry.id, label: `${t('shell.new')}: ${t(entry.label)}`, icon: entry.icon, onSelect: () => entry.run({ t, path }) })),
    ...(disabled.includes('files') ? [] : [{ id: 'templates', label: t('shell.template.title'), icon: LayoutTemplateIcon, onSelect: () => requestTemplateGallery(null) }]),
    ...(props.aiEnabled === true ? [{ id: 'ai', label: t('shell.ai.open'), icon: SparklesIcon, onSelect: () => toggleCompanionAi(companionTab) }] : []),
    { id: 'companion', label: t('shell.palette.toggleCompanion'), icon: PanelRightIcon, onSelect: () => toggleCompanion(companionTab, companionLast) },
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
        actions: hitActions(hit, t),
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
