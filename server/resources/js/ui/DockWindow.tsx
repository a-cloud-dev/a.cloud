import { useRef, type KeyboardEvent, type ReactNode } from 'react'
import { useT } from '@/i18n'
import { ChevronUpIcon, Maximize2Icon, Minimize2Icon, MinusIcon, XIcon } from 'lucide-react'
import { IconButton } from './Button'
import { fieldAfter } from './dom/nextField'
import { useBackCloses } from './hooks/useBackCloses'
import { useSeenArea } from './useSeenArea'
import { useDockFocus } from './useDockFocus'
import { useIsPhone } from './hooks/useMediaQuery'
import { LINES_TOUCH } from './lineField'
import { cn } from './shadcn/utils'

export type DockSize = 'small' | 'normal' | 'large'

type Props = {
  title: string
  size: DockSize
  onSize: (size: DockSize) => void
  onClose?: () => void
  note?: string
  noteStays?: boolean
  takesFocus?: boolean
  away?: boolean
  footer?: ReactNode
  children: ReactNode
}

const FRAME = 'pointer-events-auto flex min-h-0 flex-col overflow-hidden border border-border bg-popover text-popover-foreground shadow-lg outline-none md:rounded-t-lg'

const SIZES: Record<DockSize, string> = {
  small: 'shrink-0 md:w-56 md:min-w-44 md:shrink',
  normal: 'max-md:fixed max-md:inset-0 md:h-140 md:max-h-full md:w-panel md:min-w-60 md:shrink',
  large: 'max-md:fixed max-md:inset-0 md:fixed md:inset-10 md:z-10 md:rounded-lg',
}

function Header({ title, size, onSize, onClose, note, noteStays = false, titleRef }: Omit<Props, 'children' | 'footer' | 'takesFocus' | 'away'> & { titleRef: React.RefObject<HTMLButtonElement | null> }) {
  const t = useT()
  const small = size === 'small'
  const large = size === 'large'
  return (
    <header className="@container flex h-toolbar shrink-0 items-center gap-1 border-b border-border bg-muted pr-1 pl-1">
      <h2 className="min-w-0 flex-1">
        <button ref={titleRef} type="button" data-slot="dock-title" title={title} aria-expanded={!small} onClick={() => onSize(small ? 'normal' : 'small')} className="flex h-control w-full min-w-0 cursor-pointer items-center rounded-md px-2 text-left text-base font-semibold outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40">
          <span className="truncate">{title}</span>
        </button>
      </h2>
      {note ? <span className={cn('text-xs text-subtle', noteStays ? 'min-w-0 truncate' : 'hidden shrink-0 @xs:inline')}>{note}</span> : null}
      <IconButton small icon={small ? ChevronUpIcon : MinusIcon} label={small ? t('plugin.dock.restore') : t('plugin.dock.small')} onClick={() => onSize(small ? 'normal' : 'small')} />
      {small ? null : (
        <span className="max-md:hidden">
          <IconButton small icon={large ? Minimize2Icon : Maximize2Icon} label={large ? t('plugin.dock.smaller') : t('plugin.dock.large')} onClick={() => onSize(large ? 'normal' : 'large')} />
        </span>
      )}
      {onClose ? <IconButton small icon={XIcon} label={t('common.close')} onClick={onClose} /> : null}
    </header>
  )
}

export function DockWindow(props: Props) {
  const { title, size, onSize, takesFocus = false, away = false, footer, children } = props
  const frame = useRef<HTMLDivElement>(null)
  const body = useRef<HTMLDivElement>(null)
  const titleRef = useRef<HTMLButtonElement>(null)
  const small = size === 'small'
  const phone = useIsPhone()
  const onFocus = useDockFocus({ frame, body, title: titleRef }, small, takesFocus)
  useBackCloses(!away && phone && !small, () => onSize('small'))
  useSeenArea(frame, !away && phone && !small)
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const own = event.target instanceof Node && event.currentTarget.contains(event.target)
    if (!own || small || event.defaultPrevented || event.nativeEvent.isComposing) return
    if (event.key === 'Tab' && !event.shiftKey && !event.altKey && !event.ctrlKey && event.target instanceof HTMLElement) {
      const next = fieldAfter(event.currentTarget, event.target)
      if (!next) return
      event.preventDefault()
      next.focus()
      if (next instanceof HTMLInputElement) next.select()
      return
    }
    if (event.key !== 'Escape') return
    event.preventDefault()
    onSize(size === 'large' ? 'normal' : 'small')
  }
  return (
    <div ref={frame} role="dialog" aria-label={title} tabIndex={-1} data-slot="dock-window" data-size={size} data-away={away || undefined} onKeyDown={onKeyDown} className={cn(FRAME, SIZES[size], away && '!hidden')}>
      <Header {...props} titleRef={titleRef} />
      <div ref={body} data-slot="dock-body" hidden={small} onFocus={onFocus} className={cn('scroll-thin flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-3 [&>*]:shrink-0 [&>button]:self-start', LINES_TOUCH, small && 'hidden')}>
        {children}
      </div>
      {footer ? (
        <footer hidden={small} className={cn('flex shrink-0 flex-wrap items-center gap-2 border-t border-border px-3 py-2 pointer-coarse:[&_button]:min-h-11 pointer-coarse:[&_button]:min-w-11', small && 'hidden')}>
          {footer}
        </footer>
      ) : null}
    </div>
  )
}
