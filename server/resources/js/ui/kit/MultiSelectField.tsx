import { useId, useState, type ReactNode } from 'react'
import { CheckIcon, ChevronDownIcon } from 'lucide-react'
import { Icon } from '../Icon'
import { Popover, PopoverContent, PopoverTrigger } from '../shadcn/popover'
import { cn } from '../shadcn/utils'

export type MultiOption = { id: string; label: string; lead?: ReactNode }

export function MultiSelectField({ label, hideLabel, plain, options, value, onChange, name, disabled }: {
  label: string
  hideLabel?: boolean
  plain?: boolean
  options: readonly MultiOption[]
  value: readonly string[]
  onChange: (value: string[]) => void
  name?: string
  disabled?: boolean
}) {
  const [open, setOpen] = useState(false)
  const labelId = useId()
  const selected = options.filter((option) => value.includes(option.id))
  const toggle = (id: string) => onChange(value.includes(id) ? value.filter((item) => item !== id) : [...value, id])
  return (
    <div className={cn('grid gap-1', plain && 'w-full')}>
      {name ? <input type="hidden" name={name} value={value.join(',')} /> : null}
      <span id={labelId} className={hideLabel ? 'sr-only' : 'text-xs text-muted-foreground'}>{label}</span>
      <Popover open={open} onOpenChange={setOpen}>
        <PopoverTrigger asChild>
          <button
            type="button"
            disabled={disabled}
            aria-labelledby={`${labelId} ${labelId}-value`}
            aria-haspopup="listbox"
            aria-expanded={open}
            className={cn('flex min-h-control w-full cursor-pointer items-center gap-2 rounded-md border px-2 py-1 text-left text-sm outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/25 disabled:cursor-not-allowed disabled:opacity-50', plain ? 'border-transparent hover:bg-accent disabled:hover:bg-transparent' : 'border-input bg-background')}
          >
            <span id={`${labelId}-value`} className="flex min-w-0 flex-1 flex-wrap gap-1">
              {selected.map((option) => (
                <span key={option.id} className="inline-flex items-center gap-1 rounded-sm border border-border bg-muted px-1.5 text-sm">
                  {option.lead}
                  {option.label}
                </span>
              ))}
              {plain && selected.length === 0 ? <span className="text-subtle">{'\u2014'}</span> : null}
            </span>
            <Icon icon={ChevronDownIcon} size={16} className={cn('shrink-0 text-muted-foreground', plain && 'opacity-0')} />
          </button>
        </PopoverTrigger>
        <PopoverContent role="listbox" aria-multiselectable aria-labelledby={labelId} align="start" className="max-h-80 w-(--radix-popover-trigger-width) overflow-y-auto px-0 py-1">
          {options.map((option) => {
            const on = value.includes(option.id)
            return (
              <button key={option.id} type="button" role="option" aria-selected={on} onClick={() => toggle(option.id)} className={cn('flex min-h-dense w-full cursor-pointer items-center gap-2 px-3 text-left text-sm hover:bg-accent', on && 'font-medium')}>
                <span className="flex size-4 shrink-0 items-center justify-center">{on ? <Icon icon={CheckIcon} size={16} /> : null}</span>
                {option.lead}
                {option.label}
              </button>
            )
          })}
        </PopoverContent>
      </Popover>
    </div>
  )
}
