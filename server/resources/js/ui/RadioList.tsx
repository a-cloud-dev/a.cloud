import type { ReactNode } from 'react'
import { RadioGroup } from 'radix-ui'
import { cn } from './shadcn/utils'

type RadioOption<T extends string> = { id: T; label: ReactNode; hint?: string; disabled?: boolean }

type Props<T extends string> = { label: string; value: T; options: readonly RadioOption<T>[]; onChange: (value: T) => void; className?: string }

export function RadioList<T extends string>({ label, value, options, onChange, className }: Props<T>) {
  const pick = (next: string) => {
    const match = options.find((option) => option.id === next)
    if (match) onChange(match.id)
  }
  return (
    <RadioGroup.Root data-slot="radio-list" aria-label={label} value={value} onValueChange={pick} className={cn('flex flex-col gap-0.5', className)}>
      {options.map((option) => (
        <label key={option.id} className="flex min-h-row cursor-pointer has-disabled:cursor-not-allowed has-disabled:opacity-50 items-center gap-2.5 rounded-md px-2 text-sm hover:bg-accent has-focus-visible:ring-2 has-focus-visible:ring-ring/40">
          <RadioGroup.Item value={option.id} disabled={option.disabled} className="flex size-4 shrink-0 cursor-pointer items-center justify-center rounded-full border border-input bg-background outline-none data-[state=checked]:border-primary">
            <RadioGroup.Indicator className="size-2 rounded-full bg-primary" />
          </RadioGroup.Item>
          <span className="flex min-w-0 flex-col">
            <span>{option.label}</span>
            {option.hint ? <span className="text-xs text-muted-foreground">{option.hint}</span> : null}
          </span>
        </label>
      ))}
    </RadioGroup.Root>
  )
}
