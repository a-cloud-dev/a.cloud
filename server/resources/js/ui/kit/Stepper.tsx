import { useReducer } from 'react'
import { InlineInput } from './InlineInput'
import { ToolbarButton } from './ToolbarButton'
import { MinusIcon, PlusIcon } from 'lucide-react'

type Props = { label: string; value: number; min?: number; max?: number; step?: number; decreaseLabel: string; increaseLabel: string; onChange: (value: number) => void }

const merge = (state: { text: string | null }, change: { text: string | null }) => ({ ...state, ...change })

export function Stepper({ label, value, min = 1, max = 400, step = 1, decreaseLabel, increaseLabel, onChange }: Props) {
  const [state, patch] = useReducer(merge, { text: null })
  const clamp = (next: number) => Math.min(max, Math.max(min, next))
  const commit = (raw: string) => {
    const parsed = Number(raw.replace(',', '.'))
    patch({ text: null })
    if (Number.isFinite(parsed) && raw.trim() !== '') onChange(clamp(Math.round(parsed)))
  }
  return (
    <div className="inline-flex items-center gap-px">
      <ToolbarButton icon={MinusIcon} label={decreaseLabel} width={28} disabled={value <= min} onClick={() => onChange(clamp(value - step))} />
      <InlineInput
        label={label}
        width={44}
        align="center"
        selectOnFocus
        value={state.text ?? String(value)}
        onChange={(event) => patch({ text: event.target.value })}
        onBlur={(event) => commit(event.target instanceof HTMLInputElement ? event.target.value : '')}
        onKeyDown={(event) => {
          if (event.key === 'Enter') commit(event.target instanceof HTMLInputElement ? event.target.value : '')
          if (event.key === 'ArrowUp') onChange(clamp(value + step))
          if (event.key === 'ArrowDown') onChange(clamp(value - step))
        }}
        inputProps={{ inputMode: 'numeric' }}
      />
      <ToolbarButton icon={PlusIcon} label={increaseLabel} width={28} disabled={value >= max} onClick={() => onChange(clamp(value + step))} />
    </div>
  )
}
