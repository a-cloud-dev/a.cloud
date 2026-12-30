import { Children, isValidElement, useId, useState, type ChangeEventHandler, type InputHTMLAttributes, type ReactNode, type TextareaHTMLAttributes } from 'react'
import { useT } from '@/i18n'
import { IconButton } from './Button'
import { useFieldCheck } from './useFieldCheck'
import { Icon } from './Icon'
import { Menu } from './Menu'
import { lineClass, lineLabelClass } from './lineField'
import { Textarea as PlainTextarea, inputClass } from './shadcn/input'
import { Switch as SwitchBase } from './shadcn/switch'
import { cn } from './shadcn/utils'
import { CheckIcon, ChevronDownIcon, EyeIcon, EyeOffIcon, MinusIcon } from 'lucide-react'

type AnyChange = ChangeEventHandler<HTMLInputElement | HTMLTextAreaElement>

type TextFieldProps = Omit<InputHTMLAttributes<HTMLInputElement>, 'size' | 'color' | 'onChange'> & {
  onChange?: AnyChange
  label: string
  error?: string | null
  helper?: string
  trailing?: ReactNode
  filled?: boolean
  line?: boolean
}

const labelClass = 'text-xs font-medium text-muted-foreground'

function Note({ id, error, helper, className }: { id: string; error?: string | null; helper?: string; className?: string }) {
  const text = error ?? helper
  if (!text) return null
  return (
    <p id={id} role={error ? 'alert' : undefined} className={cn('text-xs', error ? 'text-destructive' : 'text-muted-foreground', className)}>
      {text}
    </p>
  )
}

export function TextField({ label, error, helper, trailing, filled, line = false, className, id, type: wanted, ...rest }: TextFieldProps) {
  const generated = useId()
  const inputId = id ?? generated
  const note = `${inputId}-note`
  const [shown, setShown] = useState(false)
  const t = useT()
  const type = wanted === 'password' && shown ? 'text' : wanted
  const eye = wanted === 'password' ? <IconButton small icon={shown ? EyeOffIcon : EyeIcon} label={shown ? t('field.hidePassword') : t('field.showPassword')} onClick={() => setShown(!shown)} /> : null
  const isSaid = filled || (line && rest.placeholder === label)
  const check = useFieldCheck()
  const wrong = error ?? check.fault
  const message = wrong ?? helper
  return (
    <div data-slot="field" data-line={line || undefined} className={cn('w-full', line ? lineClass : 'flex flex-col gap-1', wrong && line && 'border-destructive', className)}>
      <label htmlFor={inputId} className={isSaid ? 'sr-only' : line ? lineLabelClass : labelClass}>
        {label}
      </label>
      <div className={line ? 'flex h-10 min-w-0 flex-1 items-center gap-1 text-base' : cn(inputClass, 'items-center gap-1 px-0 focus-within:border-ring focus-within:ring-3 focus-within:ring-ring/25 has-[input:disabled]:bg-muted has-[input:disabled]:text-muted-foreground', wrong && 'border-destructive')}>
        <input
          id={inputId}
          type={type}
          aria-invalid={wrong ? true : undefined}
          aria-describedby={message ? note : undefined}
          className={cn('h-full min-w-0 flex-1 bg-transparent outline-none placeholder:text-subtle', !line && 'px-3')}
          {...rest}
          onInvalid={check.onInvalid}
          onInput={check.onInput}
        />
        {trailing || eye ? (
          <span className="flex shrink-0 items-center gap-1 pr-1 text-muted-foreground">
            {trailing}
            {eye}
          </span>
        ) : null}
      </div>
      <Note id={note} error={wrong} helper={helper} className={line ? 'basis-full pb-2' : undefined} />
    </div>
  )
}

export const SecretField = (props: Omit<TextFieldProps, 'type' | 'line'>) => <TextField {...props} type="password" autoComplete="new-password" autoCapitalize="none" autoCorrect="off" spellCheck={false} />

type SelectChange = (event: { target: { value: string } }) => void

type SelectFieldProps = {
  fit?: boolean
  label: string
  children: ReactNode
  value?: string | number
  defaultValue?: string | number
  name?: string
  disabled?: boolean
  hideLabel?: boolean
  mixed?: string
  error?: string | null
  helper?: string
  onChange?: SelectChange
}

type Choice = { value: string; label: ReactNode; disabled: boolean }

function choicesOf(children: ReactNode): Choice[] {
  return Children.toArray(children).flatMap((child) => {
    if (!isValidElement<{ value?: string | number; disabled?: boolean; children?: ReactNode }>(child)) return []
    const value = child.props.value === undefined ? '' : String(child.props.value)
    return [{ value, label: child.props.children, disabled: child.props.disabled === true }]
  })
}

export function SelectField({ fit, label, children, value, defaultValue, name, disabled, hideLabel, mixed, error, helper, onChange }: SelectFieldProps) {
  const choices = choicesOf(children)
  const [picked, setOwn] = useState<string | null>(null)
  const own = picked ?? (defaultValue === undefined ? (choices[0]?.value ?? '') : String(defaultValue))
  const current = value === undefined ? own : String(value)
  const labelId = useId()
  const valueId = useId()
  const noteId = useId()
  const note = error ?? helper
  const shown = choices.find((choice) => choice.value === current)
  return (
    <div data-slot="field" data-fit={fit || undefined} className={cn("flex flex-col gap-1", fit ? "w-fit max-w-full" : "w-full")}>
      <span id={labelId} className={hideLabel ? 'sr-only' : labelClass}>
        {label}
      </span>
      {name ? <input type="hidden" name={name} value={current} /> : null}
      <Menu
        label={label}
        trigger={
          <button type="button" disabled={disabled} aria-labelledby={`${labelId} ${valueId}`} aria-describedby={note ? noteId : undefined} data-invalid={error ? true : undefined} className={cn(inputClass, error && 'border-destructive', 'cursor-pointer items-center justify-between gap-2 text-left hover:bg-sidebar')}>
            <span id={valueId} className={cn('min-w-0 truncate', mixed && 'text-subtle')}>{mixed ?? shown?.label ?? ' '}</span>
            <Icon icon={ChevronDownIcon} size={14} className="text-subtle" />
          </button>
        }
        entries={choices.map((choice) => ({
          id: choice.value,
          label: choice.label,
          disabled: choice.disabled,
          selected: mixed === undefined && choice.value === current,
          onSelect: () => {
            setOwn(choice.value)
            onChange?.({ target: { value: choice.value } })
          },
        }))}
      />
      <Note id={noteId} error={error} helper={helper} />
    </div>
  )
}

type SwitchProps = {
  checked: boolean
  onChange: (checked: boolean) => void
  label: string
  disabled?: boolean
}

export function Switch({ checked, onChange, label, disabled }: SwitchProps) {
  return <SwitchBase checked={checked} disabled={disabled} onCheckedChange={onChange} aria-label={label} />
}

type CheckboxProps = Omit<InputHTMLAttributes<HTMLInputElement>, 'type'> & { label: string; mixed?: boolean }

export function Checkbox({ label, className, checked, defaultChecked, onChange, disabled, name, mixed = false }: CheckboxProps) {
  return (
    <label data-slot="checkbox-field" className={cn('inline-flex min-h-control pointer-coarse:min-h-11 max-w-full cursor-pointer items-center gap-2 text-base has-disabled:cursor-default has-disabled:opacity-50', className)}>
      <span className="relative inline-flex size-4 shrink-0">
        <input
          type="checkbox"
          ref={(box) => void (box && (box.indeterminate = mixed))}
          name={name}
          checked={checked}
          defaultChecked={defaultChecked}
          onChange={onChange}
          disabled={disabled}
          className="peer m-0 size-4 shrink-0 cursor-pointer appearance-none rounded-sm border border-subtle enabled:hover:border-primary bg-background outline-none checked:border-primary checked:bg-primary indeterminate:border-primary indeterminate:bg-primary focus-visible:ring-2 focus-visible:ring-ring/40 disabled:cursor-default"
        />
        <CheckIcon className="pointer-events-none absolute inset-0.5 size-3 text-primary-foreground opacity-0 peer-checked:opacity-100" strokeWidth={3} />
        {mixed ? <MinusIcon className="pointer-events-none absolute inset-0.5 size-3 text-primary-foreground" strokeWidth={3} /> : null}
      </span>
      <span className="min-w-0 wrap-break-word">{label}</span>
    </label>
  )
}

type TextareaFieldProps = Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, 'size'> & {
  label: string
  error?: string | null
  helper?: string
}

export function TextareaField({ label, error, helper, className, id, ...rest }: TextareaFieldProps) {
  const generated = useId()
  const areaId = id ?? generated
  const note = `${areaId}-note`
  const check = useFieldCheck()
  const wrong = error ?? check.fault
  const message = wrong ?? helper
  return (
    <div data-slot="field" className={cn('flex w-full flex-col gap-1', className)}>
      <label htmlFor={areaId} className={labelClass}>
        {label}
      </label>
      <PlainTextarea
        id={areaId}
        aria-invalid={wrong ? true : undefined}
        aria-describedby={message ? note : undefined}
        className={cn(wrong && 'border-destructive')}
        {...rest}
        onInvalid={check.onInvalid}
        onInput={check.onInput}
      />
      <Note id={note} error={wrong} helper={helper} />
    </div>
  )
}
