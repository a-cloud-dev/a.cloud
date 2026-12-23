import type { ReactNode } from 'react'
import { Popover, type Rect } from './Popover'

type Props = { open: boolean; rect: Rect | null; label: string; children: ReactNode }

export function FloatingToolbar({ open, rect, label, children }: Props) {
  return (
    <Popover focus="keep" padding="none" open={open} target={rect} side="top" role="toolbar" label={label}>
      <div className="flex items-center gap-0.5 p-1">{children}</div>
    </Popover>
  )
}
