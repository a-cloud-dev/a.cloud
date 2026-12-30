import type { ReactNode } from 'react'

type Props = { children: ReactNode; end?: ReactNode; label: string }

export function Toolbar({ children, end, label }: Props) {
  return (
    <div role="toolbar" aria-label={label} data-slot="toolbar" className="mb-4 flex min-h-control flex-wrap items-center gap-2">
      {children}
      {end ? <div className="ml-auto flex flex-wrap items-center justify-end gap-2">{end}</div> : null}
    </div>
  )
}

export const ROW_CLASS = 'group cursor-pointer outline-none focus-visible:bg-accent'
export const HOVER_ACTION = 'md:opacity-0 md:group-hover:opacity-100 md:group-focus-visible:opacity-100 md:focus-within:opacity-100 md:has-data-[state=open]:opacity-100'
