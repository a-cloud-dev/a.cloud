import { useState } from 'react'
import { useLocale, useT } from '@/i18n'
import { SelectField, TextField } from './Fields'
import { ToggleChip } from './kit/ToggleChip'

const UNITS = { GB: 1000 ** 3, TB: 1000 ** 4 } as const
const QUICK = [
  [5, 'GB'],
  [50, 'GB'],
  [200, 'GB'],
  [1, 'TB'],
] as const

type Unit = keyof typeof UNITS
type State = { bytes: number | null; amount: string; unit: Unit }

function stateOf(bytes: number | null): State {
  if (bytes === null) return { bytes, amount: '', unit: 'GB' }
  const unit: Unit = bytes >= UNITS.TB && bytes % (UNITS.TB / 100) === 0 ? 'TB' : 'GB'
  return { bytes, amount: String(Math.round((bytes / UNITS[unit]) * 100) / 100), unit }
}

function bytesOf(amount: string, unit: Unit): number | null {
  const parsed = Number(amount)
  return Number.isFinite(parsed) && parsed > 0 ? Math.round(parsed * UNITS[unit]) : null
}

type Props = { name: string; label: string; defaultValue?: number | null; error?: string | null }

export function SizeField({ name, label, defaultValue = null, error }: Props) {
  const t = useT()
  const locale = useLocale()
  const [changed, setState] = useState<State | null>(null)
  const state = changed ?? stateOf(defaultValue)
  const enter = (amount: string, unit: Unit) => setState({ amount, unit, bytes: bytesOf(amount, unit) })
  return (
    <div className="grid gap-2">
      <input type="hidden" name={name} value={state.bytes ?? ''} />
      <div className="flex items-start gap-2">
        <TextField
          label={label}
          type="number"
          inputMode="decimal"
          min="0.01"
          step="any"
          placeholder={t('size.unlimited')}
          value={state.amount}
          error={error}
          onChange={(event) => enter(event.target.value, state.unit)}
        />
        <div className="w-24 shrink-0">
          <SelectField label={t('size.unit')} value={state.unit} onChange={(event) => enter(state.amount, event.target.value === 'TB' ? 'TB' : 'GB')}>
            <option value="GB">GB</option>
            <option value="TB">TB</option>
          </SelectField>
        </div>
      </div>
      <div className="flex flex-wrap gap-2">
        {QUICK.map(([amount, unit]) => (
          <ToggleChip
            key={`${amount}${unit}`}
            label={`${amount.toLocaleString(locale)} ${unit}`}
            pressed={state.bytes === amount * UNITS[unit]}
            onChange={() => setState(stateOf(amount * UNITS[unit]))}
          />
        ))}
        <ToggleChip label={t('size.unlimited')} pressed={state.bytes === null} onChange={() => setState(stateOf(null))} />
      </div>
    </div>
  )
}
