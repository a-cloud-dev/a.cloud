import { useId, useReducer } from 'react'
import { useLocale } from '@/i18n'
import { TextField } from '../Fields'
import { around, vertical } from '../keys'
import { Popover, PopoverAnchor, PopoverContent } from '../shadcn/popover'
import { cn } from '../shadcn/utils'
import { formatClockText, parseTimeText, type Clock } from './dateText'

type Props = { label: string; value: number | null; onChange: (minutes: number) => void; step?: number; error?: string | null; disabled?: boolean; onClear?: () => void; hideLabel?: boolean; clock?: Clock; placeholder?: string }

type State = { open: boolean; text: string | null; moved: number | null }
const merge = (state: State, change: Partial<State>): State => ({ ...state, ...change })

const closed: State = { open: false, text: null, moved: null }

const reveal = (option: HTMLElement | null) => void option?.scrollIntoView({ block: 'center' })

export function TimeField({ label, value, onChange, step = 30, error, disabled, onClear, hideLabel, clock, placeholder }: Props) {
  const locale = useLocale()
  const say = (minutes: number) => formatClockText(minutes, locale, clock)
  const [state, patch] = useReducer(merge, closed)
  const listId = useId()
  const text = state.text ?? (value === null ? '' : say(value))
  const times = Array.from({ length: Math.floor(1440 / step) }, (_, index) => index * step)
  const wanted = state.text === null ? value : parseTimeText(state.text)
  const active = state.moved ?? (wanted === null ? null : Math.min(times.length - 1, Math.floor(wanted / step)))
  const pick = (minutes: number) => {
    patch(closed)
    onChange(minutes)
  }
  const commit = () => {
    const parsed = state.text === null ? null : parseTimeText(state.text)
    patch(closed)
    if (parsed !== null) onChange(parsed)
    else if (state.text?.trim() === '') onClear?.()
  }
  const move = (delta: number) => {
    const from = active ?? (delta > 0 ? -1 : 0)
    patch({ open: true, moved: state.open ? around(from + delta, times.length) : (active ?? 0) })
  }
  return (
    <Popover open={state.open}>
      <PopoverAnchor asChild>
        <div>
          <TextField
            filled={hideLabel}
            label={label}
            placeholder={placeholder}
            value={text}
            error={error}
            disabled={disabled}
            role="combobox"
            autoComplete="off"
            aria-expanded={state.open}
            aria-controls={state.open ? listId : undefined}
            aria-activedescendant={state.open && active !== null ? `${listId}-${active}` : undefined}
            onClick={() => patch({ open: true })}
            onChange={(event) => patch({ text: event.target.value, open: false, moved: null })}
            onBlur={commit}
            onKeyDown={(event) => {
              if (event.nativeEvent.isComposing) return
              const step = vertical(event.key)
              if (step !== 0) {
                event.preventDefault()
                move(step)
              }
              if (event.key === 'Enter' && (state.open || state.text !== null)) {
                event.preventDefault()
                const moved = state.moved === null ? undefined : times[state.moved]
                if (moved === undefined) commit()
                else pick(moved)
              }
            }}
          />
        </div>
      </PopoverAnchor>
      <PopoverContent
        id={listId}
        role="listbox"
        aria-label={label}
        align="start"
        className="max-h-60 w-(--radix-popover-trigger-width) min-w-24 overflow-y-auto px-0 py-1"
        onOpenAutoFocus={(event) => event.preventDefault()}
        onCloseAutoFocus={(event) => event.preventDefault()}
        onEscapeKeyDown={() => patch({ open: false, moved: null })}
        onInteractOutside={(event) => event.preventDefault()}
        onMouseDown={(event) => event.preventDefault()}
        onWheel={(event) => event.stopPropagation()}
        onTouchMove={(event) => event.stopPropagation()}
      >
        {times.map((minutes, index) => (
          <div
            key={minutes}
            id={`${listId}-${index}`}
            ref={index === active ? reveal : undefined}
            role="option"
            aria-selected={index === active}
            tabIndex={-1}
            onClick={() => pick(minutes)}
            className={cn('flex min-h-dense w-full cursor-pointer items-center px-3 text-sm hover:bg-accent', index === active && 'bg-accent', minutes === value && 'font-medium')}
          >
            {say(minutes)}
          </div>
        ))}
      </PopoverContent>
    </Popover>
  )
}
