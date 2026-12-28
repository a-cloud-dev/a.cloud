import { useState } from 'react'
import { router, usePage } from '@inertiajs/react'
import type { SearchAnswer } from '@/types/api'
import { useLauncher } from '@/apps/launcher'
import { call } from '@/http/client'
import { withQuery } from '@/http/url'
import { useT } from '@/i18n'
import { useStore } from '@/store'
import { CommandPalette, type PaletteGroup, type PaletteItem } from '@/ui/CommandPalette'
import { shownKeys } from '@/ui/fileBar/entries'
import { createFileState, useFileValues, type OpenFile } from '@/ui/fileBar/state'
import { FileTypeIcon } from '@/ui/FileTypeIcon'
import { useAppBar } from '@/ui/appBar'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import { Incomplete, KIND_ICON, KIND_LABEL, resultsHref } from '@/features/search/light'
import { setAssistantOpen, useAssistantOpen } from './assistantState'
import { openOverlay, useOverlay } from './overlayState'
import { sought } from '@/ui/typedAhead'
import { useRecent } from '@/ui/recentItems'
import { HistoryIcon, SearchIcon, SparklesIcon, TextSearchIcon } from 'lucide-react'

const EMPTY: SearchAnswer = { files: [], people: [], late: [], groups: [], facets: { kinds: [], people: [], dates: [] }, parsed: [], semantic: false, reranked: false, tookMs: 0, nextCursor: null }
const NOTHING = { address: '', answer: EMPTY }
const MIN_QUERY = 2
const QUIET_MS = 180
const FILE_ITEMS = 8

function matching<T extends { label: string }>(items: T[], query: string): T[] {
  const needle = query.trim().toLowerCase()
  return needle === '' ? items : items.filter((item) => item.label.toLowerCase().includes(needle))
}

const NO_FILE = createFileState()

function useFileItems(file: OpenFile | null, query: string): { placeholder?: string; items: PaletteItem[] } {
  const t = useT()
  const values = useFileValues(file?.state ?? NO_FILE)
  if (!file?.search) return { items: [] }
  const { placeholder, commands, find } = file.search
  const text = query.trim()
  const pressable = [...file.start, ...file.end].flatMap((action) => action.items ?? [action])
  const known = new Map([...pressable, ...commands].map((command) => [command.id, command]))
  const items = [...known.values()]
    .filter(({ id }) => !values.get(id)?.disabled)
    .map(({ id, label, icon, keys }) => ({ id: `file:${id}`, label, icon: icon && PLUGIN_ICON_GLYPHS[icon], hint: shownKeys(keys), onSelect: () => file.press(id) }))
  const finding = text !== '' && find ? [{ id: 'file:find', label: t('shell.palette.find', { q: text }), icon: TextSearchIcon, onSelect: () => find(text) }] : []
  return { placeholder, items: [...finding, ...matching(items, query).slice(0, FILE_ITEMS)] }
}

export function Palette() {
  const t = useT()
  const { props } = usePage()
  const open = useOverlay() === 'palette'
  const query = useStore(sought)
  const recent = useRecent()
  const launcher = useLauncher()
  const assistantOpen = useAssistantOpen()
  const text = query.trim()
  const [longFor, setLongFor] = useState<string | null>(null)
  const longer = longFor === text
  const asked = text.length >= MIN_QUERY ? withQuery('/search', { q: text, mode: 'instant', longer: longer ? true : undefined }) : null
  const search = async (address: string, signal: AbortSignal) => ({ address, answer: await call<SearchAnswer>('get', address, undefined, signal) })
  const answered = useAsyncResult(asked, search, NOTHING, longer ? 0 : QUIET_MS)
  const found = asked === null ? EMPTY : answered.answer
  const state = !longer ? 'short' : answered.address === asked ? 'long' : 'running'

  const go = (href: string) => () => router.visit(href)
  const apps: PaletteItem[] = matching(
    launcher.apps.filter((app) => !app.locked).map((app) => ({ id: app.id, label: app.label, icon: app.mark(16), onSelect: go(app.href) })),
    query,
  )
  const createItems: PaletteItem[] = [
    ...(props.aiEnabled === true ? [{ id: 'ai', label: t('shell.ai.open'), icon: SparklesIcon, onSelect: () => setAssistantOpen(!assistantOpen) }] : []),
  ]
  const create = matching(createItems, query)
  const { file } = useAppBar()
  const inFile = useFileItems(file, query)
  const groups: PaletteGroup[] = [
    { id: 'file', heading: t('shell.palette.file'), items: inFile.items },
    { id: 'recent', heading: t('shell.palette.recent'), items: text === '' ? recent.slice(0, 5).map((item) => ({ id: item.href, label: item.title, icon: HistoryIcon, onSelect: go(item.href) })) : [] },
    { id: 'all', heading: t('shell.search'), items: text === '' ? [] : [{ id: 'all', label: t('shell.palette.showAll', { q: text }), icon: SearchIcon, onSelect: go(resultsHref(text)) }] },
    ...found.groups.map((group) => ({
      id: group.kind,
      heading: t(KIND_LABEL[group.kind]),
      items: group.hits.map((hit) => ({
        id: String(hit.id),
        label: hit.title,
        icon: hit.kind === 'file' ? <FileTypeIcon mime="" name={hit.title} isDir={false} size={16} /> : KIND_ICON[hit.kind],
        hint: hit.path,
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
        if (next) return
        sought.set('')
        setLongFor(null)
        file?.focus()
      }}
      title={t('shell.palette.title')}
      placeholder={inFile.placeholder ?? t('shell.palette.placeholder')}
      empty={t('shell.palette.empty')}
      query={query}
      onQueryChange={sought.set}
      groups={groups}
      footer={<Incomplete answer={found} state={state} longer={{ onClick: () => setLongFor(text) }} />}
    />
  )
}
