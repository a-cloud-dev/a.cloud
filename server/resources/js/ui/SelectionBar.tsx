import { useLayoutEffect, useRef, type ReactNode } from 'react'
import { EllipsisVerticalIcon, XIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Frame } from './Box'
import { Button, IconButton } from './Button'
import { useShrinkToFit } from './hooks/useShrinkToFit'
import { Menu, type MenuEntry } from './Menu'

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

export function SelectionBar(props: Props) {
  return props.count === 0 ? null : <Bar {...props} />
}

function Bar({ count, total = 0, actions, rest = NONE, onAll, onClear }: Props) {
  const t = useT()
  const place = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const element = place.current
    const scroller = element && scrollerOf(element)
    if (scroller) element.style.top = `-${getComputedStyle(scroller).paddingTop}`
  }, [])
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
    <div ref={place} data-slot="selection-bar" className="sticky top-0 z-20 flex w-full min-w-0 bg-background">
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
