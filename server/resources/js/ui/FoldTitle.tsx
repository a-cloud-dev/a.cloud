import { ChevronRightIcon } from 'lucide-react'
import { cn } from './shadcn/utils'

type Props = { title: string; short?: string; open: boolean; onFold: (open: boolean) => void }

export function FoldTitle({ title, short, open, onFold }: Props) {
  return (
    <h2 className="min-w-0 grow basis-40">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => onFold(!open)}
        className="-mx-1 flex min-h-control w-[calc(100%+0.5rem)] cursor-pointer items-center gap-1.5 rounded-md px-1 text-left text-sm outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40 pointer-coarse:min-h-11"
      >
        <ChevronRightIcon aria-hidden className={cn('size-4 shrink-0 text-muted-foreground transition-transform', open && 'rotate-90')} />
        <span className="min-w-0 shrink-0 truncate font-semibold max-w-full">{title}</span>
        {!open && short ? <span className="min-w-0 truncate font-normal text-muted-foreground" title={short}>{short}</span> : null}
      </button>
    </h2>
  )
}
