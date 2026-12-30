import { memo, useState } from 'react'
import type { RibbonGroup } from '@a-cloud/ui/ribbon'
import { MoveDownRightIcon } from 'lucide-react'
import { Icon } from '../Icon'
import { Popover } from '../Popover'
import { ToolbarButton } from '../kit/ToolbarButton'
import { cn } from '../shadcn/utils'
import { Control } from './Control'
import { Face } from './Face'
import type { Level } from './shrinking'
import { useRibbon } from './values'

const TILES = { full: 5, compact: 2 }

export function GroupBody({ group, tiles, wrap }: { group: RibbonGroup; tiles: number; wrap?: boolean }) {
  const { command } = useRibbon()
  const { corner } = group
  return (
    <div role="group" aria-label={group.label} className={cn('flex max-w-full min-w-0 items-stretch', wrap ? 'w-full flex-col-reverse gap-1 not-first:border-t not-first:border-border not-first:pt-2' : 'flex-col')}>
      <div className={cn('flex items-stretch gap-1', wrap ? 'flex-wrap' : 'h-22')}>
        {group.controls.map((control, at) => (
          <Control key={'id' in control ? control.id : at} control={control} tiles={tiles} flat={wrap} />
        ))}
      </div>
      <div className={cn('flex h-4 items-center gap-1', wrap ? 'justify-start px-1' : 'justify-center')}>
        <span aria-hidden className={cn('truncate text-xs', wrap ? 'font-medium text-muted-foreground' : 'leading-none text-subtle')}>
          {group.label}
        </span>
        {corner ? <ToolbarButton data-ribbon-item data-tip={corner.label} label={corner.label} icon={<Icon icon={MoveDownRightIcon} size={10} />} className="h-4 min-w-4" onClick={() => command(corner.id)} /> : null}
      </div>
    </div>
  )
}

function Folded({ group }: { group: RibbonGroup }) {
  const [open, setOpen] = useState(false)
  return (
    <Popover open={open} onOpenChange={setOpen} label={group.label} restoreFocus={false} trigger={<Face control={{ label: group.label, icon: group.icon, size: 'large' }} state={{}} tooltip={false} aria-haspopup="true" />}>
      <GroupBody group={group} tiles={TILES.full} />
    </Popover>
  )
}

export const Group = memo(function Group({ group, level }: { group: RibbonGroup; level: Level }) {
  return (
    <div data-group={group.id} data-level={level} className="flex shrink-0 items-stretch border-r border-border px-1.5 last:border-r-0">
      {level === 'folded' ? <Folded group={group} /> : <GroupBody group={group} tiles={TILES[level]} />}
    </div>
  )
})
