import type { ReactNode } from 'react'

export function FieldRow({ children, action }: { children: ReactNode; action: ReactNode }) {
  return (
    <div data-slot="field-row" className="flex w-full max-w-md items-start gap-2">
      <div className="min-w-0 flex-1">{children}</div>
      <div className="pt-5">{action}</div>
    </div>
  )
}
