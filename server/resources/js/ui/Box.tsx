import type { ComponentProps, ComponentPropsWithoutRef, ReactNode } from 'react'
import { cn } from './shadcn/utils'

type Tone = 'surface' | 'card' | 'muted' | 'elevated' | 'selected' | 'dashed' | 'field' | 'danger' | 'transparent'

const TONES: Record<Tone, string> = {
  surface: 'rounded-md border border-border bg-background',
  card: 'rounded-md border border-border bg-card',
  muted: 'rounded-md border border-border bg-muted',
  elevated: 'rounded-lg border border-border bg-popover shadow-md',
  selected: 'rounded-md border border-primary bg-selected',
  dashed: 'rounded-md border border-dashed border-border',
  field: 'rounded-lg border border-input bg-background focus-within:border-ring focus-within:ring-3 focus-within:ring-ring/25',
  danger: 'rounded-md border border-destructive bg-background',
  transparent: 'rounded-md border border-transparent',
}

type FrameProps = ComponentProps<'div'> & {
  tone?: Tone
  children: ReactNode
}

export function Frame({ tone = 'surface', className, children, ...rest }: FrameProps) {
  return (
    <div data-slot="frame" className={cn(TONES[tone], className)} {...rest}>
      {children}
    </div>
  )
}

type FieldsetFrameProps = ComponentPropsWithoutRef<'fieldset'> & {
  invalid?: boolean
  children: ReactNode
}

export function FieldsetFrame({ invalid = false, className, children, ...rest }: FieldsetFrameProps) {
  return (
    <fieldset data-slot="fieldset-frame" className={cn('grid gap-0.5 rounded-md border p-2', invalid ? 'border-destructive' : 'border-input', className)} {...rest}>
      {children}
    </fieldset>
  )
}

type MediaFrameProps = ComponentPropsWithoutRef<'img'>

export function MediaFrame({ className, ...rest }: MediaFrameProps) {
  return <img data-slot="media-frame" className={cn('rounded-md border border-border', className)} {...rest} />
}
