import type { ComponentProps } from 'react'
import { cn } from './utils'

export const inputClass =
  'flex h-control w-full min-w-0 rounded-md border border-input bg-background px-3 text-base text-foreground transition-[border-color,box-shadow] duration-100 outline-none placeholder:text-subtle focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/25 disabled:cursor-not-allowed disabled:bg-muted disabled:text-muted-foreground aria-invalid:border-destructive aria-invalid:ring-destructive/20'

export function Input({ className, type, ...props }: ComponentProps<'input'>) {
  return <input type={type} data-slot="input" className={cn(inputClass, className)} {...props} />
}

export function Textarea({ className, ...props }: ComponentProps<'textarea'>) {
  return <textarea data-slot="textarea" className={cn(inputClass, 'h-auto min-h-16 py-1.5', className)} {...props} />
}
