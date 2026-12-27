import type { ReactNode } from 'react'

export function UploadCorner({ label, children }: { label: string; children: ReactNode }) {
  return (
    <section aria-label={label} className="fixed right-4 bottom-20 z-1300 flex max-h-64 w-80 max-w-[calc(100vw-2rem)] flex-col gap-2 overflow-y-auto rounded-md border border-border bg-card p-3 shadow-lg md:bottom-4">
      {children}
    </section>
  )
}
