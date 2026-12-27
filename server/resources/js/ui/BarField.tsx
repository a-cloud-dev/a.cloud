import { useId, useState, type FocusEvent, type KeyboardEvent, type Ref } from 'react'
import { useT } from '@/i18n'
import { ListFilterIcon } from 'lucide-react'
import { IconButton } from './Button'
import { vertical } from './keys'
import { Icon, type LucideIcon } from './Icon'
import { InputSuggestions } from './kit/InputSuggestions'
import { SearchField } from './kit/SearchField'
import { cn } from './shadcn/utils'
import { SIGNAL_TEXT, type Signal } from './theme/signal'

export type BarEntry = { id: string; label: string; note?: string; icon?: LucideIcon; signal?: Signal; keys?: string; run: () => void }

type Props = {
  placeholder: string
  value: string
  onChange: (text: string) => void
  onEnter: (text: string) => void
  onEverywhere: (text: string) => void
  filter?: { label: string; press: () => void }
  entries: readonly BarEntry[]
  inputRef: Ref<HTMLInputElement>
  autoFocus?: boolean
}

const CLOSED = { open: false, active: -1 }

function EntryLine({ entry }: { entry: BarEntry }) {
  return (
    <>
      <span className={cn('inline-flex w-4 shrink-0', entry.signal ? SIGNAL_TEXT[entry.signal] : 'text-muted-foreground')}>{entry.icon ? <Icon icon={entry.icon} size={16} /> : null}</span>
      <span className="min-w-0 flex-1 truncate">
        {entry.label}
        {entry.note ? <span className="ml-2 text-xs text-muted-foreground">{entry.note}</span> : null}
      </span>
      {entry.keys ? <kbd className="font-sans text-xs text-muted-foreground max-md:hidden">{entry.keys}</kbd> : null}
    </>
  )
}

export function BarField({ placeholder, value, onChange, onEnter, onEverywhere, filter, entries, inputRef, autoFocus }: Props) {
  const t = useT()
  const id = useId()
  const [anchor, setAnchor] = useState<HTMLDivElement | null>(null)
  const [list, setList] = useState(CLOSED)
  const shown = list.open ? entries : []
  const chosen = shown[list.active]
  const words = value.trim()

  const run = (entry: BarEntry | undefined) => {
    setList(CLOSED)
    entry?.run()
  }
  const enter = (text: string) => {
    setList(CLOSED)
    onEnter(text)
  }
  const leave = (event: FocusEvent) => {
    if (!event.currentTarget.contains(event.relatedTarget)) setList(CLOSED)
  }
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.nativeEvent.isComposing) return
    if (event.key === 'Escape' && shown.length > 0) {
      event.preventDefault()
      return setList(CLOSED)
    }
    if (event.key === 'Enter' && event.shiftKey && words !== '') {
      event.preventDefault()
      setList(CLOSED)
      return onEverywhere(words)
    }
    const step = vertical(event.key)
    if (step === 0) return
    event.preventDefault()
    setList({ open: true, active: Math.min(entries.length - 1, Math.max(-1, list.active + step)) })
  }

  return (
    <div ref={setAnchor} data-slot="bar-field" onBlur={leave} className="w-full min-w-0">
      <SearchField
        inputRef={inputRef}
        label={placeholder}
        placeholder={placeholder}
        value={value}
        onChange={(text) => {
          onChange(text)
          setList({ open: true, active: -1 })
        }}
        onClear={() => enter('')}
        onSubmit={() => (chosen ? run(chosen) : enter(words))}
        onKeyDown={onKeyDown}
        trailing={filter ? <IconButton small icon={ListFilterIcon} label={filter.label} onClick={filter.press} /> : undefined}
        inputProps={{
          autoFocus,
          role: 'combobox',
          'aria-expanded': shown.length > 0,
          'aria-controls': shown.length > 0 ? id : undefined,
          'aria-activedescendant': chosen ? `${id}-${list.active}` : undefined,
          'aria-autocomplete': 'list',
        }}
      />
      <InputSuggestions asWide anchor={shown.length > 0 ? anchor : null} id={id} label={t('search.suggestions')} active={list.active} onPick={(index) => run(shown[index])} options={shown.map((entry) => ({ id: entry.id, label: <EntryLine entry={entry} /> }))} />
    </div>
  )
}
