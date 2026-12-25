import { memo, useId, useRef, useState } from 'react'
import type { RibbonTab } from '@a-cloud/ui/ribbon'
import { useT } from '@/i18n'
import { ChevronDownIcon, ChevronUpIcon } from 'lucide-react'
import { IconButton } from '../Button'
import { useFolded } from './useFolded'
import { useKeyTips } from './useKeyTips'
import { useMediaQuery } from '../hooks/useMediaQuery'
import { useOutsideClick } from '../hooks/useOutsideClick'
import { Panel } from './Panel'
import { PhoneRibbon } from './PhoneRibbon'
import { TabBar } from './TabBar'
import { useTabs } from './useTabs'
import { RibbonContext, type Ribbon as Wiring } from './values'

export type RibbonProps = { wiring: Wiring; label: string; tabs: readonly RibbonTab[]; file?: string; onFile: () => void; onTab: (id: string) => void }

function Wide({ wiring, label, tabs: all, file, onFile, onTab }: RibbonProps) {
  const t = useT()
  const rootRef = useRef<HTMLDivElement>(null)
  const panel = useId()
  const { tabs, active, choose } = useTabs(all, wiring.values, onTab)
  const [folded, fold] = useFolded()
  const [peek, setPeek] = useState(false)
  const tips = useKeyTips(rootRef)
  useOutsideClick(rootRef, () => setPeek(false), peek)
  const pick = (id: string) => {
    choose(id)
    if (folded) setPeek(true)
  }
  const toggle = () => {
    setPeek(false)
    fold()
  }
  return (
    <div ref={rootRef} data-slot="ribbon" className="relative shrink-0 border-b border-border bg-background select-none print:hidden" onKeyDown={(event) => (event.key === 'Escape' ? setPeek(false) : undefined)}>
      <div className="flex items-center justify-between gap-2 border-b border-border bg-sidebar">
        <TabBar tabs={tabs} active={active?.id} panel={panel} label={label} file={file} onFile={onFile} onPick={pick} onFold={toggle} />
        <span className="pr-1">
          <IconButton small icon={folded ? ChevronDownIcon : ChevronUpIcon} label={t(folded ? 'ribbon.unfold' : 'ribbon.fold')} onClick={toggle} />
        </span>
      </div>
      {active && (!folded || peek) ? (
        <div className={folded ? 'absolute inset-x-0 top-full z-20 border-b border-border bg-background shadow-lg' : undefined} onClick={() => setPeek(false)}>
          <Panel key={active.id} tab={active} id={panel} />
        </div>
      ) : null}
      {tips.map((tip) => (
        <kbd key={tip.code} data-slot="key-tip" className="pointer-events-none fixed z-50 rounded-xs bg-foreground px-1 font-sans text-xs text-background" style={{ left: tip.left, top: tip.top }}>
          {tip.code}
        </kbd>
      ))}
    </div>
  )
}

export const Ribbon = memo(function Ribbon(props: RibbonProps) {
  const phone = useMediaQuery('(max-width: 767px)')
  return <RibbonContext value={props.wiring}>{phone ? <PhoneRibbon {...props} /> : <Wide {...props} />}</RibbonContext>
})
