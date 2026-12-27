import { useId, useState, type KeyboardEvent } from 'react'
import { useLocale, useT } from '@/i18n'
import { Checkbox, SelectField, TextareaField, TextField } from '@/ui/Fields'
import { vertical } from '@/ui/keys'
import { ColorButton } from '@/ui/kit/ColorButton'
import { DateField } from '@/ui/kit/DateField'
import { formatTimeText, parseTimeText } from '@/ui/kit/dateText'
import { InputSuggestions } from '@/ui/kit/InputSuggestions'
import { formatNumberText, parseNumberText, roundTo } from '@/ui/kit/numberText'
import { TimeField } from '@/ui/kit/TimeField'
import type { FieldAsked } from '../surface/protocol.ts'
import { colourOf, type Draft } from './askedFields.ts'
import { PaletteIcon } from 'lucide-react'

type Props = { field: FieldAsked; draft: Draft; error: string | undefined; change: (draft: Draft) => void }
type WrittenProps = Omit<Props, 'draft'> & { text: string; mixed: string | undefined; hint: string | undefined }

function NumberField({ field, text, mixed, hint, error, change }: WrittenProps) {
  const locale = useLocale()
  const [typed, setTyped] = useState(false)
  const { label, required, unit, least, most, step = 1 } = field
  const value = parseNumberText(text, locale, unit)
  const show = (next: number) => change(formatNumberText(next, locale, unit))
  const move = (event: KeyboardEvent) => {
    const way = -vertical(event.key)
    if (way === 0) return
    event.preventDefault()
    show(Math.min(most ?? Infinity, Math.max(least ?? -Infinity, roundTo((value ?? 0) + way * step, unit))))
  }
  const settle = () => {
    if (typed && value !== null) show(value)
    setTyped(false)
  }
  return (
    <TextField
      label={label}
      role="spinbutton"
      inputMode="decimal"
      autoComplete="off"
      aria-valuenow={value ?? undefined}
      aria-valuemin={least}
      aria-valuemax={most}
      aria-valuetext={value === null ? mixed : [text, unit].filter(Boolean).join(' ')}
      value={text}
      placeholder={hint}
      required={required}
      error={error}
      trailing={unit ? <span className="pr-2 text-sm">{unit}</span> : undefined}
      onKeyDown={move}
      onBlur={settle}
      onChange={(event) => {
        setTyped(true)
        change(event.target.value)
      }}
    />
  )
}

const NONE_ACTIVE = -1

type Offer = { all: boolean; active: number }

function SuggestedField({ field, text, hint, error, change }: WrittenProps) {
  const t = useT()
  const id = useId()
  const [anchor, setAnchor] = useState<HTMLElement | null>(null)
  const [offer, setOffer] = useState<Offer | null>(null)
  const { label, required, maxLength, suggestions = [] } = field
  const wanted = text.trim().toLowerCase()
  const shown = offer ? suggestions.filter((one) => offer.all || one.toLowerCase().includes(wanted)) : []
  const open = shown.length > 0
  const active = open ? (offer?.active ?? NONE_ACTIVE) : NONE_ACTIVE
  const pick = (index: number) => {
    setOffer(null)
    change(shown[index] ?? text)
  }
  const press = (event: KeyboardEvent) => {
    const step = vertical(event.key)
    if (step !== 0) {
      event.preventDefault()
      setOffer(open ? { all: offer?.all ?? false, active: Math.min(shown.length - 1, Math.max(0, active + step)) } : { all: true, active: NONE_ACTIVE })
    }
    if (event.key === 'Enter' && active !== NONE_ACTIVE) {
      event.preventDefault()
      pick(active)
    }
    if (event.key === 'Escape' && open) {
      event.preventDefault()
      event.stopPropagation()
      setOffer(null)
    }
  }
  return (
    <div ref={setAnchor}>
      <TextField
        label={label}
        role="combobox"
        autoComplete="off"
        aria-autocomplete="list"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        aria-activedescendant={active === NONE_ACTIVE ? undefined : `${id}-${active}`}
        value={text}
        placeholder={hint}
        required={required}
        maxLength={maxLength}
        error={error}
        onClick={() => setOffer({ all: true, active: NONE_ACTIVE })}
        onBlur={() => setOffer(null)}
        onKeyDown={press}
        onChange={(event) => {
          setOffer({ all: false, active: NONE_ACTIVE })
          change(event.target.value)
        }}
      />
      <InputSuggestions asWide anchor={open ? anchor : null} id={id} label={t('plugin.suggestions')} active={active} onPick={pick} options={shown.map((one) => ({ id: one, label: one }))} />
    </div>
  )
}

function ColourField({ field, text, mixed, error, change }: WrittenProps) {
  const t = useT()
  const { label, none, required } = field
  return (
    <TextField
      label={label}
      autoComplete="off"
      value={text}
      placeholder={mixed ?? none}
      required={required}
      error={error}
      onChange={(event) => change(event.target.value)}
      trailing={<ColorButton label={t('plugin.colour.choose', { label })} icon={PaletteIcon} value={colourOf(text)} none={none ?? null} onPick={(colour) => change(colour ?? '')} />}
    />
  )
}

export function AskedField({ field, draft, error, change }: Props) {
  const t = useT()
  const { label, required, maxLength } = field
  const mixed = draft === null ? t('plugin.mixed') : undefined
  const text = draft === null ? '' : String(draft)
  const hint = mixed ?? field.example
  const written = { field, text, mixed, hint, error, change }
  switch (field.kind) {
    case 'checkbox':
      return <Checkbox label={label} mixed={mixed !== undefined} checked={draft === true} onChange={(event) => change(event.target.checked)} />
    case 'textarea':
      return <TextareaField label={label} value={text} placeholder={hint} required={required} maxLength={maxLength} error={error} onChange={(event) => change(event.target.value)} />
    case 'select':
      return (
        <SelectField label={label} value={text} mixed={mixed} error={error} onChange={(event) => change(event.target.value)}>
          {(field.options ?? []).map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </SelectField>
      )
    case 'date':
      return <DateField label={label} value={text === '' ? null : text} placeholder={mixed} error={error} onChange={(iso) => change(iso ?? '')} />
    case 'time':
      return <TimeField label={label} value={text === '' ? null : parseTimeText(text)} placeholder={mixed} error={error} onChange={(minutes) => change(formatTimeText(minutes))} onClear={() => change('')} />
    case 'number':
      return <NumberField {...written} />
    case 'colour':
      return <ColourField {...written} />
    case 'password':
      return <TextField type="password" autoComplete="new-password" spellCheck={false} label={label} value={text} placeholder={hint} required={required} maxLength={maxLength} error={error} onChange={(event) => change(event.target.value)} />
    case 'text':
      if (field.suggestions) return <SuggestedField {...written} />
      return <TextField label={label} value={text} placeholder={hint} required={required} maxLength={maxLength} error={error} onChange={(event) => change(event.target.value)} />
  }
}
