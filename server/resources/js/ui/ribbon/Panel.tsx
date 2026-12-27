import { useRef } from 'react'
import type { RibbonTab } from '@a-cloud/ui/ribbon'
import { useRovingItems } from '../hooks/useRovingItems'
import { useShrinkToFit } from '../hooks/useShrinkToFit'
import { Group } from './Group'
import { levelsAfter, shrinkSteps } from './shrinking'

export function Panel({ tab, id }: { tab: RibbonTab; id: string }) {
  const rootRef = useRef<HTMLDivElement>(null)
  const steps = shrinkSteps(tab.groups)
  const levels = levelsAfter(steps, useShrinkToFit(rootRef, steps.length, tab.id))
  useRovingItems(rootRef)
  return (
    <div ref={rootRef} id={id} role="toolbar" aria-label={tab.label} data-ribbon-panel className="flex items-stretch overflow-x-auto overflow-y-hidden px-1 py-1 whitespace-nowrap">
      {tab.groups.map((group) => (
        <Group key={group.id} group={group} level={levels.get(group.id) ?? 'full'} />
      ))}
    </div>
  )
}
