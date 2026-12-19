import { appSearchHref, wantsEverywhere } from '@/features/search/light'
import { useReducer, useRef } from 'react'
import { router, usePage } from '@inertiajs/react'
import type { FileEntry, PluginEditorView } from '@/types/api'
import { httpApi } from '@/http/client'
import { withQuery } from '@/http/url'
import { useT } from '@/i18n'
import { FileTypeIcon } from '@/ui/FileTypeIcon'
import { Skeleton } from '@/ui/Skeleton'
import { RowButton, SearchField } from '@/ui/kit'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'
import { useDebounced } from '@/ui/hooks/useDebounced'
import { useHotkeys } from '@/ui/hooks/useHotkeys'
import { useOutsideClick } from '@/ui/hooks/useOutsideClick'
import { cn } from '@/ui/cn'
import { openEntry } from './openEntry'
import { initialSearch, searchReducer } from './searchState'

const MIN_QUERY = 2
const DEBOUNCE_MS = 180
type Found = { q: string; entries: FileEntry[] }

function Results({
  q,
  entries,
  active,
  pluginEditors,
}: {
  q: string
  entries: readonly FileEntry[] | null
  active: number
  pluginEditors: readonly PluginEditorView[]
}) {
  const t = useT()
  if (entries === null) {
    return (
      <div className="flex flex-col gap-2 px-3 py-2">
        <Skeleton className="h-8" />
        <Skeleton className="h-8" />
      </div>
    )
  }
  if (entries.length === 0) return <p className="p-3 text-sm text-muted-foreground">{t('search.none', { q })}</p>
  return (
    <ul role="listbox" aria-label={t('search.suggestions')} className="p-0">
      {entries.map((entry, index) => (
        <li key={entry.id} id={`suggest-${entry.id}`} role="option" aria-selected={active === index}>
          <RowButton tabIndex={-1} className={cn('h-9 rounded-none px-3', active === index && 'bg-accent')} onClick={() => openEntry(entry, pluginEditors)}>
            <FileTypeIcon mime={entry.mime} name={entry.name} isDir={entry.isDir} size={20} />
            <span className="truncate font-medium">{entry.name}</span>
            <span className="ml-auto truncate text-xs text-muted-foreground">{entry.owner.displayName}</span>
          </RowButton>
        </li>
      ))}
    </ul>
  )
}

export function SearchBox() {
  const t = useT()
  const { props } = usePage<{ query?: string }>()
  const inputRef = useRef<HTMLInputElement>(null)
  const rootRef = useRef<HTMLDivElement>(null)
  const [state, dispatch] = useReducer(searchReducer, initialSearch)
  const value = state.typed ?? props.query ?? ''
  const debounced = useDebounced(value.trim(), DEBOUNCE_MS)
  const showResults = state.open && state.typed !== null && debounced.length >= MIN_QUERY
  const found = useAsyncResult<Found | null>(showResults ? debounced : null, (q) => httpApi.suggest(q).then((list) => ({ q, entries: list.entries.slice(0, 8) })), null, 0)
  const loaded = found !== null && found.q === debounced ? found.entries : null
  const known = loaded ?? []

  useHotkeys((event) => {
    if (event.key !== '/') return
    event.preventDefault()
    inputRef.current?.focus()
  })
  useOutsideClick(rootRef, () => dispatch({ type: 'close' }), state.open)

  const submit = () => {
    const q = value.trim()
    const chosen = known[state.active]
    if (chosen) {
      dispatch({ type: 'close' })
      openEntry(chosen, props.pluginEditors ?? [])
      return
    }
    if (q) {
      dispatch({ type: 'close' })
      router.visit(withQuery('/files/search', { q }))
    }
  }

  return (
    <div ref={rootRef} className="relative w-full max-w-180">
      <SearchField
        inputRef={inputRef}
        label={t('search.label')}
        placeholder={t('search.placeholder')}
        clearLabel={t('search.clear')}
        value={value}
        squareBottom={showResults}
        onSubmit={submit}
        onFocus={() => dispatch({ type: 'open' })}
        onChange={(text) => dispatch({ type: 'type', value: text })}
        onClear={() => {
          dispatch({ type: 'type', value: '' })
          inputRef.current?.focus()
        }}
        onKeyDown={(event) => {
          if (showResults && (event.key === 'ArrowDown' || event.key === 'ArrowUp')) {
            event.preventDefault()
            dispatch({ type: 'step', delta: event.key === 'ArrowDown' ? 1 : -1, count: known.length })
          } else if (wantsEverywhere(event) && value.trim()) {
            event.preventDefault()
            router.visit(appSearchHref(value, 'file'))
          } else if (event.key === 'Escape') dispatch({ type: 'close' })
        }}
        inputProps={{
          role: 'combobox',
          'aria-expanded': showResults,
          'aria-controls': showResults ? 'search-results' : undefined,
          'aria-activedescendant': showResults && known[state.active] ? `suggest-${known[state.active].id}` : undefined,
          'aria-autocomplete': 'list',
        }}
      />
      {showResults ? (
        <div id="search-results" className="absolute inset-x-0 top-full z-20 overflow-hidden rounded-b-lg border border-t-0 border-border bg-popover py-1 shadow-md">
          <Results q={debounced} entries={loaded} active={state.active} pluginEditors={props.pluginEditors ?? []} />
        </div>
      ) : null}
    </div>
  )
}
