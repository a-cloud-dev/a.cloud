import { useState, type ReactElement, type ReactNode } from 'react'
import { Menu, type MenuEntry } from '../Menu'
import { cn } from '../shadcn/utils'
import { ToolbarButton } from './ToolbarButton'

export type SelectOption<T extends string> = { value: T; label: ReactNode; text?: string; description?: string; icon?: ReactElement }

type Props<T extends string> = {
  label: string
  value: T
  options: readonly SelectOption<T>[]
  onChange: (value: T) => void
  onHighlight?: (value: T | null) => void
  width?: number
  field?: boolean
  pill?: boolean
  property?: boolean
  tooltip?: boolean
  disabled?: boolean
  restoreFocus?: boolean
}

const MODES = {
  bordered: 'justify-between border border-input bg-background px-2.5 text-foreground hover:bg-sidebar',
  property: 'w-full justify-start px-2 in-data-[slot=property-value]:-ml-2 text-foreground [&>svg:last-child]:ml-auto [&>svg:last-child]:opacity-0 hover:[&>svg:last-child]:opacity-100 focus-visible:[&>svg:last-child]:opacity-100',
}

export function Select<T extends string>({ label, value, options, onChange, onHighlight, width, field, pill, property, tooltip, disabled, restoreFocus }: Props<T>) {
  const [open, setOpen] = useState(false)
  const current = options.find((option) => option.value === value)
  const entries: MenuEntry[] = options.map((option) => ({
    id: option.value,
    label: option.label,
    icon: option.icon,
    description: option.description,
    selected: option.value === value,
    onHighlight: (on) => onHighlight?.(on ? option.value : null),
    onSelect: () => onChange(option.value),
  }))
  const fill = field === true && width !== undefined
  const mode = property ? MODES.property : field || pill ? MODES.bordered : undefined
  return (
    <span data-slot="select" className={cn('inline-flex', (property || fill) && 'w-full', fill && 'min-w-0')}>
      <Menu
        open={open}
        onOpenChange={setOpen}
        restoreFocus={restoreFocus}
        trigger={<ToolbarButton label={label} tooltip={tooltip} disabled={disabled} icon={property || pill ? current?.icon : undefined} text={current?.text ?? (typeof current?.label === 'string' ? current.label : '')} menu width={width ?? (field ? 120 : pill ? 96 : undefined)} className={cn(mode, fill && 'w-full')} style={fill ? { minWidth: 0, maxWidth: width } : undefined} />}
        entries={entries}
      />
    </span>
  )
}
