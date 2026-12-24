import type { ComponentProps } from 'react'
import { Checkbox as CheckboxPrimitive } from 'radix-ui'
import { Check, Minus } from 'lucide-react'
import { cn } from './utils'

export function Checkbox({ className, children, ...props }: ComponentProps<typeof CheckboxPrimitive.Root>) {
  const Mark = props.checked === 'indeterminate' ? Minus : Check
  return (
    <CheckboxPrimitive.Root
      data-slot="checkbox"
      className={cn('peer relative m-0 after:absolute after:-inset-1.25 inline-flex size-4 shrink-0 items-center justify-center rounded-sm border border-subtle bg-background align-middle enabled:hover:border-primary outline-none focus-visible:ring-2 focus-visible:ring-ring/40 disabled:cursor-default disabled:opacity-50 data-[state=indeterminate]:border-primary data-[state=indeterminate]:bg-primary data-[state=indeterminate]:text-primary-foreground data-[state=checked]:border-primary data-[state=checked]:bg-primary data-[state=checked]:text-primary-foreground', className)}
      {...props}
    >
      <CheckboxPrimitive.Indicator data-slot="checkbox-indicator" className="flex items-center justify-center">
        {children ?? <Mark className="size-3" strokeWidth={3} />}
      </CheckboxPrimitive.Indicator>
    </CheckboxPrimitive.Root>
  )
}
