import { useState } from 'react'
import { Grid2X2Icon, PanelLeftIcon, PresentationIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { ToolbarButton } from '@/ui/kit'
import type { AdapterContext } from '@/ui/editor/adapter'
import { SlideShow } from './SlideShow'
import { SLIDE_SORTER } from './SlideSorter'

export function PresentControls({ session, panel, setPanel }: AdapterContext) {
  const t = useT()
  const [running, setRunning] = useState(false)
  const sorting = panel === SLIDE_SORTER
  const viewLabel = t(sorting ? 'office.deck.normalView' : 'office.deck.sorter')
  return (
    <>
      <ToolbarButton label={viewLabel} text={viewLabel} icon={sorting ? <PanelLeftIcon className="size-4" /> : <Grid2X2Icon className="size-4" />} onClick={() => setPanel?.(sorting ? null : SLIDE_SORTER)} />
      <ToolbarButton label={t('office.deck.present')} text={t('office.deck.present')} icon={<PresentationIcon className="size-4" />} onClick={() => setRunning(true)} />
      {running ? <SlideShow session={session} onExit={() => setRunning(false)} /> : null}
    </>
  )
}
