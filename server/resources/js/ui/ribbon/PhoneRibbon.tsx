import { useId, useState } from 'react'
import { PaletteIcon } from 'lucide-react'
import { Button } from '../Button'
import { Sheet, SheetContent, SheetTitle } from '../shadcn/sheet'
import { GroupBody } from './Group'
import type { RibbonProps } from './Ribbon'
import { TabBar } from './TabBar'
import { useTabs } from './useTabs'

export function PhoneRibbon({ wiring, label, tabs: all, file, onFile, onTab }: RibbonProps) {
  const [open, setOpen] = useState(false)
  const panel = useId()
  const { tabs, active, choose } = useTabs(all, wiring.values, onTab)
  return (
    <div data-slot="ribbon" className="flex shrink-0 justify-center border-t border-border bg-sidebar p-1 select-none print:hidden">
      <Button variant="text" icon={PaletteIcon} aria-haspopup="dialog" onClick={() => setOpen(true)}>
        {label}
      </Button>
      <Sheet open={open} onOpenChange={setOpen}>
        <SheetContent side="bottom" aria-describedby={undefined} className="rounded-t-lg pb-2">
          <SheetTitle className="sr-only">{label}</SheetTitle>
          <TabBar tabs={tabs} active={active?.id} panel={panel} label={label} file={file} onFile={() => { setOpen(false); onFile() }} onPick={choose} />
          <div id={panel} role="toolbar" aria-label={active?.label} data-ribbon-panel className="scroll-thin flex min-h-0 flex-row flex-wrap content-start items-start gap-x-4 gap-y-3 overflow-y-auto border-t border-border p-2">
            {active?.groups.map((group) => (
              <GroupBody key={group.id} group={group} tiles={3} wrap />
            ))}
          </div>
        </SheetContent>
      </Sheet>
    </div>
  )
}
