import { Grid2X2Icon } from 'lucide-react'
import { ToolbarButton } from '@/ui/kit'
import { useFocusWhen } from '@/ui/hooks/useFocusWhen'
import { useT } from '@/i18n'
import type { AdapterContext } from '@/ui/editor/adapter'
import { useDeckView } from './useDeckView'
import { SLIDE_SORTER } from './SlideSorter'
import { TransitionControl } from './TransitionControl'

export function Status(context: AdapterContext) {
  const { session } = context
  const t = useT()
  const sorting = context.panel === SLIDE_SORTER
  const sorterButton = useFocusWhen<HTMLButtonElement>(!sorting)
  const view = useDeckView(session)
  return (
    <>
      <span data-testid="engine-status-slide">{t('office.deck.slideOf', { n: view.current + 1, total: view.slides.length })}</span>
      {view.selected.length > 0 ? <span data-testid="engine-status-selection">{t('office.deck.selected', { n: view.selected.length })}</span> : null}
      <ToolbarButton ref={sorterButton} label={t('office.deck.sorter')} icon={<Grid2X2Icon className="size-4" />} pressed={sorting} onClick={() => context.setPanel?.(sorting ? null : SLIDE_SORTER)} />
      <TransitionControl {...context} />
    </>
  )
}
