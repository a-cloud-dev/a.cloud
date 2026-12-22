import { useId, useReducer, useState, type KeyboardEvent } from 'react'
import { Button } from './Button'
import { chipQuery, withChip } from './chipInput/tokens'
import { useDebouncedCallback } from './hooks/useDebouncedCallback'
import { InlineInput } from './kit'
import { InputSuggestions } from './kit/InputSuggestions'

export type ChipSuggestion = { id: string; label: string; detail?: string; insert: string }

export type ChipInputProps = {
  label: string
  value: string
  onChange: (value: string) => void
  suggestions: readonly ChipSuggestion[]
  suggestionsLabel: string
  onQuery: (query: string) => void
  action?: { label: string; onSelect: () => void } | null
}

type State = { open: boolean; active: number }

const MIN_CHARS = 2
const LOOKUP_MS = 200

export function ChipInput({ label, value, onChange, suggestions, suggestionsLabel, onQuery, action = null }: ChipInputProps) {
  const listId = useId()
  const [box, setBox] = useState<HTMLElement | null>(null)
  const [state, set] = useReducer((current: State, next: Partial<State>) => ({ ...current, ...next }), { open: false, active: 0 })
  const lookup = useDebouncedCallback(onQuery, LOOKUP_MS)
  const shown = state.open ? suggestions : []
  const active = Math.min(state.active, Math.max(0, shown.length - 1))

  const clear = () => {
    lookup('')
    onQuery('')
  }

  const change = (text: string) => {
    onChange(text)
    const query = chipQuery(text)
    const wanted = query.length >= MIN_CHARS
    set({ open: wanted, active: 0 })
    if (wanted) lookup(query)
    else clear()
  }

  const pick = (index: number) => {
    const item = shown[index]
    if (!item) return
    onChange(withChip(value, item.insert))
    set({ open: false })
    clear()
  }

  const onKeyDown = (event: KeyboardEvent) => {
    if (shown.length === 0 || event.nativeEvent.isComposing) return
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault()
      set({ active: (active + (event.key === 'ArrowDown' ? 1 : -1) + shown.length) % shown.length })
    } else if (event.key === 'Enter' || event.key === 'Tab') {
      event.preventDefault()
      pick(active)
    } else if (event.key === 'Escape') {
      event.stopPropagation()
      set({ open: false })
    }
  }

  return (
    <div ref={setBox} data-slot="chip-input" className="border-b border-border">
      <InlineInput
        variant="plain"
        label={label}
        value={value}
        onChange={(event) => change(event.target.value)}
        onKeyDown={onKeyDown}
        onBlur={() => set({ open: false })}
        inputProps={{ autoComplete: 'off', 'aria-autocomplete': 'list', 'aria-controls': shown.length > 0 ? listId : undefined, 'aria-activedescendant': shown.length > 0 ? `${listId}-${active}` : undefined }}
        startIcon={<span className="w-12 shrink-0 -translate-y-1 text-base text-subtle">{label}</span>}
        endAdornment={
          action ? (
            <Button variant="text" compact onClick={action.onSelect}>
              {action.label}
            </Button>
          ) : null
        }
      />
      <InputSuggestions
        anchor={shown.length > 0 ? box : null}
        label={suggestionsLabel}
        id={listId}
        active={active}
        onPick={pick}
        options={shown.map((item) => ({
          id: item.id,
          label: (
            <span className="flex min-w-0 items-baseline gap-2">
              <span className="truncate">{item.label}</span>
              {item.detail ? <span className="truncate text-xs text-subtle">{item.detail}</span> : null}
            </span>
          ),
        }))}
      />
    </div>
  )
}
