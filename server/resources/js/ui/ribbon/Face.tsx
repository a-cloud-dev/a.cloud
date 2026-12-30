import { forwardRef, type ButtonHTMLAttributes } from 'react'
import type { RibbonValue } from '@a-cloud/ui/ribbon'
import { ToolbarButton } from '../kit/ToolbarButton'
import { PLUGIN_ICON_GLYPHS } from '../pluginIcons'
import { cn } from '../shadcn/utils'

type FaceControl = { label: string; icon: keyof typeof PLUGIN_ICON_GLYPHS; size?: 'large' | 'small'; text?: boolean; hint?: string; shortcut?: string; tip?: string }

type Props = ButtonHTMLAttributes<HTMLButtonElement> & { control: FaceControl; state: RibbonValue; menu?: boolean; pressed?: boolean; tooltip?: boolean }

const LARGE = 'h-full min-w-12 max-w-24 flex-col justify-start gap-1 px-1.5 pt-2 text-xs leading-tight whitespace-normal [&>span]:line-clamp-2 [&>span]:whitespace-normal'
const SMALL = 'h-7 min-w-7 pointer-coarse:min-h-11 pointer-coarse:min-w-11'

export const Face = forwardRef<HTMLButtonElement, Props>(function Face({ control, state, menu, pressed, tooltip = true, className, ...rest }, ref) {
  const Glyph = PLUGIN_ICON_GLYPHS[control.icon]
  const large = control.size === 'large'
  const label = state.label ?? control.label
  return (
    <ToolbarButton
      ref={ref}
      {...rest}
      data-ribbon-item
      data-tip={control.tip ?? label}
      label={control.hint ? `${label}: ${control.hint}` : label}
      shortcut={control.shortcut}
      tooltip={tooltip}
      icon={<Glyph aria-hidden className={large ? 'size-6' : 'size-4'} />}
      text={large || control.text ? label : undefined}
      menu={menu && !large}
      pressed={state.mixed ? undefined : pressed}
      aria-pressed={state.mixed ? 'mixed' : pressed}
      disabled={state.disabled || rest.disabled}
      className={cn(large ? LARGE : SMALL, state.mixed && 'bg-accent/50', className)}
    />
  )
})
