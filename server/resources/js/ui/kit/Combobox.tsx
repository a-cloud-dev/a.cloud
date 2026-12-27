import { useId, useReducer, type ReactElement, type ReactNode } from 'react'
import { Icon } from '../Icon'
import { Popover } from '../Popover'
import { InlineInput } from './InlineInput'
import { Option } from './Option'
import { ChevronDownIcon } from 'lucide-react'

type ComboOption = { value: string; label: ReactNode; text: string }

type Props = { label: string; value: string; options: readonly ComboOption[]; onChange: (value: string) => void; onHighlight?: (value: string | null) => void; onTyped?: (text: string) => void; typedWins?: boolean; width?: number | string; popupWidth?: number; lead?: ReactElement; variant?: 'outlined' | 'plain'; disabled?: boolean; labelled?: boolean }

type State = { open: boolean; text: string | null; index: number }
const merge = (state: State, change: Partial<State>): State => ({ ...state, ...change })

export function Combobox({ label, value, options, onChange, onHighlight, onTyped, typedWins, width = 160, popupWidth, lead, variant = 'outlined', disabled, labelled }: Props) {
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
  const commit = () => {
    const typed = state.text?.trim()
    const exact = shown.find((option) => option.text.toLowerCase() === typed?.toLowerCase())
    if (onTyped && typed && !exact && state.index === 0 && (typedWins || shown.length === 0)) {
      close()
      return onTyped(typed)
    }
    const option = exact && state.index === 0 ? exact : shown[state.index]
    if (option) pick(option)
  }
  return (
    <Popover
      focus="keep"
      open={state.open && shown.length > 0}
      size="match"
      padding="list"
      role="listbox"
      side="bottom"
      label={label}
      anchor={
        <div data-slot={labelled ? 'field' : undefined} style={{ width }}>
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
                commit()
              }
              if (event.key === 'Escape' && state.open) {
                event.preventDefault()
                event.stopPropagation()
                close()
              }
            }}
            endAdornment={<span className="inline-flex flex-none text-subtle"><Icon icon={ChevronDownIcon} size={14} /></span>}
            inputProps={{ role: 'combobox', 'aria-expanded': state.open, 'aria-autocomplete': 'list', 'aria-controls': state.open ? listId : undefined, 'aria-activedescendant': state.open && shown[state.index] ? `${listId}-${state.index}` : undefined }}
          />
        </div>
      }
      id={listId}
      width={popupWidth}
    >
      {shown.map((option, index) => (
        <Option
          key={option.value}
          id={`${listId}-${index}`}
          selected={option.value === value}
          active={index === state.index}
          onPick={() => pick(option)}
          onHover={() => {
            patch({ index })
            onHighlight?.(option.value)
          }}
        >
          {option.label}
        </Option>
      ))}
    </Popover>
  )
}
