import { useRef, type KeyboardEvent, type ReactNode } from 'react'
import { ChevronUpIcon, Maximize2Icon, Minimize2Icon, MinusIcon, XIcon } from 'lucide-react'
import { IconButton } from './Button'
import { useBackCloses } from './hooks/useBackCloses'
import { useDockFocus } from './hooks/useDockFocus'
import { useMediaQuery } from './hooks/useMediaQuery'
import { cn } from './shadcn/utils'

export type DockSize = 'small' | 'normal' | 'large'

export type DockTexts = { small: string; restore: string; large: string; smaller: string; close: string }

type Props = {
  title: string
  size: DockSize
  onSize: (size: DockSize) => void
  onClose?: () => void
  note?: string
  takesFocus?: boolean
  away?: boolean
  texts: DockTexts
  footer?: ReactNode
  children: ReactNode
}

const FILLS_PHONE = '(max-width: 767px)'

const FRAME = 'pointer-events-auto flex min-h-0 flex-col overflow-hidden border border-border bg-popover text-popover-foreground shadow-lg outline-none md:rounded-t-lg'

const SIZES: Record<DockSize, string> = {
  small: 'shrink-0 md:w-56 md:min-w-44 md:shrink',
  normal: 'max-md:fixed max-md:inset-0 md:h-140 md:max-h-full md:w-panel md:min-w-60 md:shrink',
  large: 'max-md:fixed max-md:inset-0 md:fixed md:inset-10 md:z-10 md:rounded-lg',
}

function Header({ title, size, onSize, onClose, note, texts, titleRef }: Omit<Props, 'children' | 'footer' | 'takesFocus' | 'away'> & { titleRef: React.RefObject<HTMLButtonElement | null> }) {
  const small = size === 'small'
  const large = size === 'large'
  return (
    <header className="@container flex h-toolbar shrink-0 items-center gap-1 border-b border-border bg-muted pr-1 pl-1">
      <h2 className="min-w-0 flex-1">
        <button ref={titleRef} type="button" data-slot="dock-title" title={title} aria-expanded={!small} onClick={() => onSize(small ? 'normal' : 'small')} className="flex h-control w-full min-w-0 cursor-pointer items-center rounded-md px-2 text-left text-base font-semibold outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40">
          <span className="truncate">{title}</span>
        </button>
      </h2>
      {note ? <span className="hidden shrink-0 text-xs text-subtle @xs:inline">{note}</span> : null}
      <IconButton small icon={small ? ChevronUpIcon : MinusIcon} label={small ? texts.restore : texts.small} onClick={() => onSize(small ? 'normal' : 'small')} />
      {small ? null : (
        <span className="max-md:hidden">
          <IconButton small icon={large ? Minimize2Icon : Maximize2Icon} label={large ? texts.smaller : texts.large} onClick={() => onSize(large ? 'normal' : 'large')} />
        </span>
      )}
      {onClose ? <IconButton small icon={XIcon} label={texts.close} onClick={onClose} /> : null}
    </header>
  )
}

export function DockWindow(props: Props) {
  const { title, size, onSize, takesFocus = false, away = false, footer, children } = props
  const frame = useRef<HTMLDivElement>(null)
  const body = useRef<HTMLDivElement>(null)
  const titleRef = useRef<HTMLButtonElement>(null)
  const small = size === 'small'
  const phone = useMediaQuery(FILLS_PHONE)
  const onFocus = useDockFocus({ frame, body, title: titleRef }, small, takesFocus)
  useBackCloses(!away && phone && !small, () => onSize('small'))
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const own = event.target instanceof Node && event.currentTarget.contains(event.target)
    if (event.key !== 'Escape' || !own || small || event.defaultPrevented || event.nativeEvent.isComposing) return
    event.preventDefault()
    onSize(size === 'large' ? 'normal' : 'small')
  }
  return (
    <div ref={frame} role="dialog" aria-label={title} tabIndex={-1} data-slot="dock-window" data-size={size} data-away={away || undefined} onKeyDown={onKeyDown} className={cn(FRAME, SIZES[size], away && '!hidden')}>
      <Header {...props} titleRef={titleRef} />
      <div ref={body} data-slot="dock-body" hidden={small} onFocus={onFocus} className={cn('scroll-thin flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-3 [&>*]:shrink-0 [&>button]:self-start', small && 'hidden')}>
        {children}
      </div>
      {footer ? (
        <footer hidden={small} className={cn('flex shrink-0 flex-wrap items-center gap-2 border-t border-border px-3 py-2', small && 'hidden')}>
          {footer}
        </footer>
      ) : null}
    </div>
  )
}
