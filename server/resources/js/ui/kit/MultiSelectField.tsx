import { useId, useState, type ReactNode } from 'react'
import { ChevronDownIcon } from 'lucide-react'
import { Icon } from '../Icon'
import { MenuButton } from '../MenuButton'
import { Popover } from '../Popover'
import { cn } from '../shadcn/utils'
import { FoundOptions } from './FoundOptions'
import { Option } from './Option'

export type MultiOption = { id: string; label: string; lead?: ReactNode }

type Props = {
  label: string
  hideLabel?: boolean
  plain?: boolean
  compact?: boolean
  options: readonly MultiOption[]
  value: readonly string[]
  some?: readonly string[]
  onToggle: (id: string, on: boolean) => void
  onCreate?: (name: string) => void
  name?: string
  disabled?: boolean
  autoFocus?: boolean
}

const FACE = 'flex min-h-control w-full cursor-pointer items-center gap-2 rounded-md border px-2 py-1 text-left text-sm outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/25 disabled:cursor-not-allowed disabled:opacity-50'
const PLAIN = 'border-transparent hover:bg-accent disabled:hover:bg-transparent in-data-[slot=property-value]:-ml-[9px]'

export function MultiSelectField({ label, hideLabel, plain, compact, options, value, some = [], onToggle, onCreate, name, disabled, autoFocus }: Props) {
  const [open, setOpen] = useState(false)
  const labelId = useId()
  const selected = options.filter((option) => value.includes(option.id))
  const toggle = (id: string) => onToggle(id, !value.includes(id))
  const popup = onCreate ? 'dialog' : 'listbox'
  const trigger = compact ? (
    <MenuButton autoFocus={autoFocus} disabled={disabled} aria-haspopup={popup} aria-expanded={open}>{label}</MenuButton>
  ) : (
    <button type="button" autoFocus={autoFocus} disabled={disabled} aria-labelledby={`${labelId} ${labelId}-value`} aria-haspopup={popup} aria-expanded={open} className={cn(FACE, plain ? PLAIN : 'border-input bg-background')}>
      <span id={`${labelId}-value`} className="flex min-w-0 flex-1 flex-wrap gap-1">
        {selected.map((option) => (
          <span key={option.id} className="inline-flex max-w-full items-center gap-1 rounded-sm border border-border bg-muted px-1.5 text-sm">
            {option.lead}
            <span className="truncate" title={option.label}>{option.label}</span>
          </span>
        ))}
        {plain && selected.length === 0 ? <span className="text-subtle">{'\u2014'}</span> : null}
      </span>
      <Icon icon={ChevronDownIcon} size={14} className={cn('shrink-0 text-subtle', plain && 'opacity-0')} />
    </button>
  )
  const list = (
    <Popover open={open} onOpenChange={setOpen} role={popup} multiselectable={onCreate ? undefined : true} label={label} size="match" padding={onCreate ? 'none' : 'list'} trigger={trigger}>
      {onCreate ? <FoundOptions label={label} options={options} value={value} some={some} onToggle={toggle} onCreate={onCreate} /> : options.map((option) => (
        <Option key={option.id} checkable selected={value.includes(option.id)} mixed={some.includes(option.id)} onPick={() => toggle(option.id)}>
          {option.lead}
          {option.label}
        </Option>
      ))}
    </Popover>
  )
  if (compact) return list
  return (
    <div className="grid w-full min-w-0 grid-cols-1 gap-1">
      {name ? <input type="hidden" name={name} value={value.join(',')} /> : null}
      <span id={labelId} className={hideLabel ? 'sr-only' : 'text-xs text-muted-foreground'}>{label}</span>
      {list}
    </div>
  )
}
