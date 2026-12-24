import { useRef } from 'react'
import { createPortal } from 'react-dom'
import { router } from '@inertiajs/react'
import { SearchIcon } from 'lucide-react'
import type { TreeNode } from '@a-cloud/ui/check'
import { resultsHref } from '@/features/search/light'
import { useT } from '@/i18n'
import { BarField, type BarEntry } from '@/ui/BarField'
import { shownKeys } from '@/ui/fileBar/entries'
import { leadToSearch, useAppBar, useAppSearch } from '@/ui/hooks/appBar'
import { BAR_SLOT, useSlot } from '@/ui/hooks/slot'
import { useHotkeys } from '@/ui/hooks/useHotkeys'
import { useToldText } from '@/ui/hooks/useToldText'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import type { Session } from './session.ts'

type Node = Extract<TreeNode, { type: 'Page' }>
type Search = NonNullable<Node['props']['search']>

const ENTRIES = 7

export function PageSearch({ session, node }: { session: Session; node: Node }) {
  const { search } = node.props
  return search ? <ShownSearch session={session} node={node} search={search} /> : null
}

const usesSlash = (session: Session) => [...session.state().tree.nodes.values()].some((node) => node.type === 'Hotkey' && node.props.keys === '/')

function ShownSearch({ session, node, search }: { session: Session; node: Node; search: Search }) {
  const t = useT()
  const target = useSlot(BAR_SLOT)
  const { searching } = useAppBar()
  const input = useRef<HTMLInputElement>(null)
  const tell = (name: string, detail: string | null) => {
    if (node.events.includes(name)) session.emit(node.id, name, detail)
  }
  const { text, type, enter } = useToldText(search.value ?? '', {
    typed: node.events.includes('searchchange') ? (typed) => tell('searchchange', typed) : undefined,
    entered: (entered) => {
      if (searching) input.current?.blur()
      tell('search', entered)
    },
  })
  useAppSearch(input)
  useHotkeys((event) => {
    if (event.key !== '/' || event.metaKey || event.ctrlKey || event.altKey || usesSlash(session)) return
    event.preventDefault()
    leadToSearch()
  })

  const words = text.trim()
  const everywhere = (query: string) => router.visit(resultsHref(query))
  const commands: BarEntry[] = (search.commands ?? [])
    .filter(({ label }) => label.toLowerCase().includes(words.toLowerCase()))
    .slice(0, ENTRIES)
    .map(({ id, label, icon, keys }) => ({ id, label, icon: icon && PLUGIN_ICON_GLYPHS[icon], keys: shownKeys(keys), run: () => tell('command', id) }))
  const wide: BarEntry[] = words === '' ? [] : [{ id: 'everywhere', label: t('shell.search.everywhereFor', { q: words }), icon: SearchIcon, keys: shownKeys('shift+enter'), run: () => everywhere(words) }]

  if (!target) return null
  return createPortal(
    <BarField
      inputRef={input}
      autoFocus={searching}
      placeholder={search.placeholder}
      texts={{ clear: t('search.clear'), entries: t('search.suggestions') }}
      value={text}
      onChange={type}
      onEnter={enter}
      onEverywhere={everywhere}
      filter={search.filter === undefined ? undefined : { label: search.filter, press: () => tell('filter', null) }}
      entries={[...commands, ...wide]}
    />,
    target,
  )
}
