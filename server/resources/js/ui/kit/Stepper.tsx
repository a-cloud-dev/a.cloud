import { useReducer } from 'react'
import { useT } from '@/i18n'
import { InlineInput } from './InlineInput'
import { ToolbarButton } from './ToolbarButton'
import { MinusIcon, PlusIcon } from 'lucide-react'

type Props = { label: string; value: number; min?: number; max?: number; step?: number; unit?: string; onChange: (value: number) => void }

const merge = (state: { text: string | null }, change: { text: string | null }) => ({ ...state, ...change })

export function Stepper({ label, value, min = 1, max = 400, step = 1, unit, onChange }: Props) {
  const t = useT()
  const [state, patch] = useReducer(merge, { text: null })
  const digits = String(step).split('.')[1]?.length ?? 0
  const rounded = (next: number) => Number(next.toFixed(digits))
  const clamp = (next: number) => rounded(Math.min(max, Math.max(min, next)))
  const shown = value.toLocaleString(undefined, { maximumFractionDigits: digits, useGrouping: false })
  const commit = (raw: string) => {
    const parsed = Number(raw.replace(',', '.'))
    patch({ text: null })
    if (Number.isFinite(parsed) && raw.trim() !== '') onChange(clamp(parsed))
  }
  return (
    <div className="inline-flex items-center gap-px">
      <ToolbarButton icon={MinusIcon} label={t('ribbon.decrease', { label })} width={28} disabled={value <= min} onClick={() => onChange(clamp(value - step))} />
      <InlineInput
        label={label}
        width={44}
        align="center"
        selectOnFocus
        value={state.text ?? shown}
        onChange={(event) => patch({ text: event.target.value })}
        onBlur={(event) => commit(event.target instanceof HTMLInputElement ? event.target.value : '')}
        onKeyDown={(event) => {
          if (event.key === 'Enter') commit(event.target instanceof HTMLInputElement ? event.target.value : '')
          if (event.key === 'ArrowUp') onChange(clamp(value + step))
          if (event.key === 'ArrowDown') onChange(clamp(value - step))
        }}
        inputProps={{ inputMode: digits > 0 ? 'decimal' : 'numeric', maxLength: 20 }}
      />
      {unit ? <span className="text-xs text-muted-foreground">{unit}</span> : null}
      <ToolbarButton icon={PlusIcon} label={t('ribbon.increase', { label })} width={28} disabled={value >= max} onClick={() => onChange(clamp(value + step))} />
    </div>
  )
}
