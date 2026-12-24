import type { ReactNode } from 'react'

export function PageMain({ children }: { children: ReactNode }) {
  return (
    <main id="main" tabIndex={-1} className="isolate min-h-0 min-w-0 flex-1 overflow-hidden bg-background outline-none">
      {children}
    </main>
  )
}
