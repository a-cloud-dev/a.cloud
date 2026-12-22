import { useId, useReducer, type ReactElement, type ReactNode } from 'react'
import { Icon } from '../Icon'
import { Popover, PopoverAnchor, PopoverContent } from '../shadcn/popover'
import { cn } from '../shadcn/utils'
import { InlineInput } from './InlineInput'
import { ChevronDownIcon } from 'lucide-react'

export type ComboOption = { value: string; label: ReactNode; text: string }

type Props = { label: string; value: string; options: readonly ComboOption[]; onChange: (value: string) => void; onHighlight?: (value: string | null) => void; width?: number | string; popupWidth?: number; lead?: ReactElement; variant?: 'outlined' | 'plain'; disabled?: boolean; labelled?: boolean }

type State = { open: boolean; text: string | null; index: number }
const merge = (state: State, change: Partial<State>): State => ({ ...state, ...change })

export function Combobox({ label, value, options, onChange, onHighlight, width = 160, popupWidth, lead, variant = 'outlined', disabled, labelled }: Props) {
  const listId = useId()
  const [state, patch] = useReducer(merge, { open: false, text: null, index: 0 })
  const current = options.find((option) => option.value === value)
  const query = state.text ?? ''
  const shown = state.text === null ? options : options.filter((option) => option.text.toLowerCase().includes(query.toLowerCase()))
  const close = () => {
    patch({ open: false, text: null, index: 0 })
    onHighlight?.(null)
  }
  const pick = (option: ComboOption) => {
    close()
    onChange(option.value)
  }
  const move = (next: number) => {
    const index = Math.min(shown.length - 1, Math.max(0, next))
    patch({ open: true, index })
    onHighlight?.(shown[index]?.value ?? null)
  }
  return (
    <Popover open={state.open && shown.length > 0}>
      <PopoverAnchor asChild>
        <div style={{ width }}>
          {labelled ? <span aria-hidden="true" className="mb-1 block text-xs font-medium text-muted-foreground">{label}</span> : null}
          <InlineInput
            label={label}
            variant={variant}
            disabled={disabled}
            startIcon={state.text === null ? lead : undefined}
            width="100%"
            selectOnFocus
            value={state.text ?? current?.text ?? value}
            onFocus={() => patch({ open: true })}
            onChange={(event) => patch({ text: event.target.value, open: true, index: 0 })}
            onBlur={close}
            onKeyDown={(event) => {
              if (event.key === 'ArrowDown') {
                event.preventDefault()
                move(state.open ? state.index + 1 : 0)
              }
              if (event.key === 'ArrowUp') {
                event.preventDefault()
                move(state.index - 1)
              }
              if (event.key === 'Enter' && state.open) {
                event.preventDefault()
                const option = shown[state.index]
                if (option) pick(option)
              }
              if (event.key === 'Escape' && state.open) {
                event.preventDefault()
                event.stopPropagation()
                close()
              }
            }}
            endAdornment={<span className="inline-flex flex-none text-muted-foreground"><Icon icon={ChevronDownIcon} size={20} /></span>}
            inputProps={{ role: 'combobox', 'aria-expanded': state.open, 'aria-autocomplete': 'list', 'aria-controls': state.open ? listId : undefined, 'aria-activedescendant': state.open && shown[state.index] ? `${listId}-${state.index}` : undefined }}
          />
        </div>
      </PopoverAnchor>
      <PopoverContent id={listId} role="listbox" aria-label={label} side="bottom" align="start" sideOffset={4} onOpenAutoFocus={(event) => event.preventDefault()} onInteractOutside={(event) => event.preventDefault()} className="max-h-80 overflow-y-auto px-0 py-1" style={{ width: popupWidth ?? 'max-content', minWidth: width }}>
        {shown.map((option, index) => (
          <button
            key={option.value}
            id={`${listId}-${index}`}
            type="button"
            role="option"
            aria-selected={option.value === value}
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => pick(option)}
            onMouseEnter={() => {
              patch({ index })
              onHighlight?.(option.value)
            }}
            className={cn('flex min-h-dense w-full cursor-pointer items-center justify-start gap-2 px-3 text-sm', option.value === value ? 'bg-accent font-medium' : index === state.index && 'bg-accent')}
          >
            {option.label}
          </button>
        ))}
      </PopoverContent>
    </Popover>
  )
}
