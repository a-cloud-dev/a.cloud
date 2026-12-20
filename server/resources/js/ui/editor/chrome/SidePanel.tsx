import { useRef, useState, type ReactNode, type RefObject } from 'react'
import { PanelLeftIcon, XIcon } from 'lucide-react'
import { useMediaQuery } from '@/ui/hooks/useMediaQuery'
import { ToolbarButton } from '@/ui/kit'
import { Sheet, SheetContent, SheetTitle } from '@/ui/shadcn/sheet'

const NARROW_QUERY = '(max-width: 767px)'

export function useNarrow(): boolean {
  return useMediaQuery(NARROW_QUERY)
}

type Props = { label: string; children: ReactNode }

export function SidePanelToggle({ label, open, onOpenChange, trigger }: { label: string; open: boolean; onOpenChange: (open: boolean) => void; trigger: RefObject<HTMLButtonElement | null> }) {
  return <ToolbarButton ref={trigger} label={label} icon={<PanelLeftIcon className="size-4" />} pressed={open} onClick={() => onOpenChange(!open)} />
}

export function SidePanelSheet({ label, open, onOpenChange, trigger, closeLabel, children }: Props & { open: boolean; onOpenChange: (open: boolean) => void; trigger: RefObject<HTMLButtonElement | null>; closeLabel?: string }) {
  return (
    <Sheet open={open} onOpenChange={onOpenChange}>
      <SheetContent data-testid="side-panel-sheet" aria-describedby={undefined} onCloseAutoFocus={(event) => {
        event.preventDefault()
        trigger.current?.focus()
      }}>
        <SheetTitle className="sr-only">{label}</SheetTitle>
        <ToolbarButton label={closeLabel ?? label} icon={<XIcon className="size-4" />} className="absolute end-2 top-1 z-10" onClick={() => onOpenChange(false)} />
        {children}
      </SheetContent>
    </Sheet>
  )
}

export function useSidePanel() {
  const [open, setOpen] = useState(false)
  const trigger = useRef<HTMLButtonElement>(null)
  return { open, setOpen, trigger }
}
