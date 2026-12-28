import { useState, type ReactNode } from 'react'
import { cn } from './shadcn/utils'
import { ChevronRightIcon } from 'lucide-react'

export function Disclosure({ title, children }: { title: string; children: ReactNode }) {
  const [open, setOpen] = useState(false)
  return (
    <div data-slot="disclosure" className="flex flex-col gap-2">
      <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="-ml-1 flex min-h-dense w-fit cursor-pointer items-center gap-1 rounded-md px-1 text-sm text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/40 pointer-coarse:min-h-11">
        <ChevronRightIcon className={cn('size-4 transition-transform', open && 'rotate-90')} />
        {title}
      </button>
      {open ? children : null}
    </div>
  )
}
