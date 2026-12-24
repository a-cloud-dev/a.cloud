import type { ReactNode } from 'react'

export function Dock({ children }: { children: ReactNode }) {
  return (
    <div data-slot="dock" className="pointer-events-none fixed inset-0 z-30 flex flex-col-reverse md:flex-row md:items-end md:gap-2 md:overflow-x-auto md:px-4 md:pt-4 lg:gap-3 lg:px-6 md:before:ml-auto md:before:content-['']">
      {children}
    </div>
  )
}
