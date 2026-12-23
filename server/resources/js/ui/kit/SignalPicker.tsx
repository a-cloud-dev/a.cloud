import { useId } from 'react'
import { CheckIcon } from 'lucide-react'
import { Icon } from '../Icon'
import { cn } from '../shadcn/utils'
import { SIGNAL_BG, type Signal } from '../theme/signal'
import { Tooltip } from './Tooltip'

type Props = { label: string; value: Signal | ''; options: readonly { value: Signal; label: string }[]; disabled?: boolean; onChange: (value: Signal) => void }

export function SignalPicker({ label, value, options, disabled, onChange }: Props) {
  const name = useId()
  return (
    <fieldset disabled={disabled} className="m-0 min-w-0 border-0 p-0 disabled:opacity-50">
      <legend className="mb-1 p-0 text-sm text-muted-foreground">{label}</legend>
      <div className="flex flex-wrap gap-1">
        {options.map((option) => (
          <Tooltip key={option.value} label={option.label}>
            <label className="flex size-7 cursor-pointer items-center justify-center rounded-full pointer-coarse:size-11">
              <input type="radio" name={name} value={option.value} checked={value === option.value} onChange={() => onChange(option.value)} aria-label={option.label} className="peer sr-only" />
              <span className={cn('flex size-5 items-center justify-center rounded-full text-background peer-focus-visible:ring-2 peer-focus-visible:ring-ring peer-focus-visible:ring-offset-2 peer-focus-visible:ring-offset-background', SIGNAL_BG[option.value])}>
                {value === option.value ? <Icon icon={CheckIcon} size={14} /> : null}
              </span>
            </label>
          </Tooltip>
        ))}
      </div>
    </fieldset>
  )
}
