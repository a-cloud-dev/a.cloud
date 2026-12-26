import type { RibbonSmall } from '@a-cloud/ui/ribbon'
import { useT } from '@/i18n'
import { Combobox } from '../kit/Combobox'
import { Select } from '../kit/Select'
import { Stepper } from '../kit/Stepper'
import { useRibbon, useValue } from './values'

type Of<K> = Extract<RibbonSmall, { kind: K }>

const NUMBER = /^\d+([.,]\d+)?$/
const TYPED_CHARS = { number: 20, text: 200 }

function typedValue(free: 'number' | 'text' | undefined, typed: string): string | null {
  const value = typed.trim()
  if (free === undefined || value === '' || value.length > TYPED_CHARS[free]) return null
  if (free === 'text') return value
  return NUMBER.test(value) && Number.isFinite(Number(value.replace(',', '.'))) ? value.replace(',', '.') : null
}

export function Pick({ control }: { control: Of<'select'> }) {
  const { command, preview } = useRibbon()
  const t = useT()
  const state = useValue(control.id)
  if (state.hidden) return null
  const width = { narrow: 64, wide: 160 }[control.width ?? 'wide']
  const label = state.label ?? control.label
  const value = state.mixed ? '' : (state.value ?? '')
  const taken = (typed: string) => {
    const value = typedValue(control.free, typed)
    if (value !== null) pick(value)
  }
  const options = control.options.map((option) => ({ value: option.value, text: option.label, label: option.font ? <span style={{ fontFamily: option.font }}>{option.label}</span> : option.label }))
  const pick = (next: string) => command(control.id, next)
  const highlight = (next: string | null) => preview(control.id, next)
  return (
    <span data-ribbon-item data-tip={control.tip ?? control.label} className="inline-flex">
      {control.typing || control.free ? (
        <Combobox label={label} variant="plain" width={width} popupWidth={Math.max(width, 176)} disabled={state.disabled} value={value} options={options} onChange={pick} onHighlight={highlight} onTyped={control.free ? taken : undefined} typedWins={control.free === 'number'} />
      ) : (
        <Select label={state.mixed ? `${label}: ${t('ribbon.mixed')}` : label} field width={width} disabled={state.disabled} value={value} options={options} onChange={pick} onHighlight={highlight} />
      )}
    </span>
  )
}

export function Count({ control }: { control: Of<'stepper'> }) {
  const { command } = useRibbon()
  const t = useT()
  const state = useValue(control.id)
  if (state.hidden) return null
  const label = state.label ?? control.label
  return (
    <span data-ribbon-item data-tip={control.tip ?? control.label} className="inline-flex items-center gap-1 text-sm">
      {label}
      <Stepper label={label} unit={control.unit} value={Number(state.value ?? control.min)} min={control.min} max={control.max} step={control.step} decreaseLabel={t('ribbon.decrease', { label: label })} increaseLabel={t('ribbon.increase', { label: label })} onChange={(next) => command(control.id, String(next))} />
    </span>
  )
}
