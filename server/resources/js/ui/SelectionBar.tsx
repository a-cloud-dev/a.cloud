import { useLayoutEffect, useRef, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { EllipsisVerticalIcon, XIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { useBarPart } from './appBar'
import { Frame } from './Box'
import { Button, IconButton } from './Button'
import { useShrinkToFit } from './hooks/useShrinkToFit'
import { Menu, type MenuEntry } from './Menu'
import { cn } from './shadcn/utils'
import { TOP_SLOT, useSlot } from './slot'

export type ChosenAction = { id: string; shown: ReactNode; entry?: MenuEntry; stays?: boolean }

type Props = {
  count: number
  total?: number
  actions: readonly ChosenAction[]
  rest?: readonly MenuEntry[]
  onAll?: () => void
  onClear?: () => void
}

const NONE: readonly MenuEntry[] = []
const SCROLLS = /auto|scroll/

function scrollerOf(element: HTMLElement): HTMLElement | null {
  const above = element.parentElement
  return above === null || SCROLLS.test(getComputedStyle(above).overflowY) ? above : scrollerOf(above)
}

const STICKY = 'sticky top-0 z-20 bg-background'

export function SelectionBar({ resting, over = false, ...props }: Props & { resting?: ReactNode; over?: boolean }) {
  if (resting !== undefined) return <Resting {...props}>{resting}</Resting>
  if (props.count === 0) return null
  return over ? <OverTitle {...props} /> : <Alone {...props} />
}

function useSticky(isStuck: boolean) {
  const ref = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const element = ref.current
    const scroller = isStuck && element && scrollerOf(element)
    if (scroller) element.style.top = `-${getComputedStyle(scroller).paddingTop}`
  }, [isStuck])
  return ref
}

function Alone(props: Props) {
  return (
    <div ref={useSticky(true)} className={cn('w-full min-w-0', STICKY)}>
      <Bar {...props} />
    </div>
  )
}

function Resting({ children, ...props }: Props & { children: ReactNode }) {
  const isChosen = props.count > 0
  return (
    <div ref={useSticky(isChosen)} data-slot="selection-place" className={cn('grid w-full min-w-0 grid-cols-1 items-center', isChosen && STICKY)}>
      <div inert={isChosen} className={cn('col-start-1 row-start-1 flex min-h-9 min-w-0 flex-col justify-center gap-2', isChosen && 'invisible')}>
        {children}
      </div>
      {isChosen ? (
        <div className="col-start-1 row-start-1 min-w-0">
          <Bar {...props} />
        </div>
      ) : null}
    </div>
  )
}

function OverTitle(props: Props) {
  const slot = useSlot(TOP_SLOT)
  useBarPart('covered', slot !== null)
  return slot && createPortal(<Bar {...props} />, slot)
}

function Bar({ count, total = 0, actions, rest = NONE, onAll, onClear }: Props) {
  const t = useT()
  const place = useRef<HTMLDivElement>(null)
  const all = onAll && count < total ? { label: t('selection.all', { n: total }), run: onAll } : undefined
  const folding = actions.filter((action) => !action.stays)
  const first = all ? 1 : 0
  const words = t.plural('selection.count', count)
  const folded = useShrinkToFit(place, first + folding.length, [words, all?.label, ...actions.map((action) => action.id)].join('|'))
  const away = folding.slice(folding.length - Math.max(0, folded - first))
  const moved = [
    ...(all && folded > 0 ? [{ id: 'all', label: all.label, onSelect: all.run }] : []),
    ...away.flatMap((action) => action.entry ?? []),
  ]
  const entries: MenuEntry[] = [...moved, ...(moved.length > 0 && rest.length > 0 ? [{ kind: 'separator' as const, id: 'rest' }] : []), ...rest]
  return (
    <div ref={place} data-slot="selection-bar" className="flex w-full min-w-0">
      <Frame role="toolbar" aria-label={t('selection.actions')} className="flex h-9 w-max flex-none items-center gap-0.5 bg-selected pr-2 pl-0.5 text-selected-foreground">
        {onClear ? <IconButton small icon={XIcon} label={t('selection.clear')} onClick={onClear} /> : null}
        <span role="status" className="mr-1 text-sm font-medium whitespace-nowrap">
          {words}
        </span>
        {all && folded === 0 ? <Button compact onClick={all.run}>{all.label}</Button> : null}
        <span aria-hidden="true" className="mx-1 h-5 w-px bg-border" />
        {actions.map((action) => (away.includes(action) ? null : <span key={action.id} className="contents">{action.shown}</span>))}
        {entries.length > 0 ? <Menu align="end" trigger={<IconButton small icon={EllipsisVerticalIcon} label={t('selection.more')} />} entries={entries} /> : null}
      </Frame>
    </div>
  )
}
