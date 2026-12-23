import { forwardRef, type ComponentProps } from 'react'
import { cn } from './shadcn/utils'

const LAYOUTS = {
  column: 'flex-col items-center gap-1',
  row: 'items-start gap-2',
  card: 'flex-col items-stretch gap-1 border border-border aria-pressed:border-primary',
}

type Props = Omit<ComponentProps<'button'>, 'className' | 'type'> & { selected: boolean; layout?: keyof typeof LAYOUTS }

export const PreviewButton = forwardRef<HTMLButtonElement, Props>(function PreviewButton({ selected, layout = 'column', ...rest }, ref) {
  return (
    <button
      ref={ref}
      type="button"
      data-slot="preview-button"
      className={cn('flex w-full min-w-0 cursor-pointer rounded-md p-1 text-foreground outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40 disabled:pointer-events-none disabled:opacity-40', LAYOUTS[layout], selected && 'bg-selected hover:bg-selected')}
      {...rest}
    />
  )
})
