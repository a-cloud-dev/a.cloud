import { forwardRef, type ButtonHTMLAttributes, type ReactElement } from 'react'
import { Icon, glyph, type LucideIcon } from '../Icon'
import { cn } from '../shadcn/utils'
import { Tooltip } from './Tooltip'
import { ChevronDownIcon } from 'lucide-react'

type Props = Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'children'> & {
  icon?: LucideIcon | ReactElement
  label: string
  shortcut?: string
  pressed?: boolean
  menu?: boolean
  text?: string
  width?: number
  tooltip?: boolean
}

const toolbarButtonClass =
  "relative pointer-coarse:after:absolute pointer-coarse:after:inset-x-0 pointer-coarse:after:-inset-y-1.5 inline-flex h-control min-w-control cursor-pointer items-center justify-center gap-1 rounded-md text-sm whitespace-nowrap text-muted-foreground outline-none select-none hover:bg-accent hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/40 disabled:pointer-events-none disabled:opacity-40 aria-pressed:bg-accent aria-pressed:text-foreground data-[state=open]:bg-accent [&_svg]:shrink-0"

const nameOf = (label: string, text: string | undefined): string => (!text || label.toLowerCase().includes(text.toLowerCase()) ? label : `${label}: ${text}`)

export const ToolbarButton = forwardRef<HTMLButtonElement, Props>(function ToolbarButton({ icon, label, shortcut, pressed, menu, text, width, tooltip = true, disabled, className, style, type = 'button', ...rest }, ref) {
  const button = (
    <button
      ref={ref}
      type={type}
      data-slot="toolbar-button"
      disabled={disabled}
      aria-label={nameOf(label, text)}
      aria-pressed={pressed}
      aria-haspopup={menu ? 'menu' : undefined}
      className={cn(toolbarButtonClass, (text || menu) && 'px-2', className)}
      style={width ? { minWidth: `min(${width}px, calc(100vw - 5rem))`, ...style } : style}
      {...rest}
    >
      {glyph(icon, 16)}
      {text ? <span className="truncate">{text}</span> : null}
      {menu ? <Icon icon={ChevronDownIcon} size={14} className="text-subtle" /> : null}
    </button>
  )
  return tooltip ? (
    <Tooltip label={label} shortcut={shortcut}>
      {button}
    </Tooltip>
  ) : (
    button
  )
})
