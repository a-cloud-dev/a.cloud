import { useState, type ReactNode } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { cn } from '@/ui/cn'
import { Dialog } from '@/ui/Dialog'
import { LINES_TOUCH } from '@/ui/lineField'
import type { Session } from './session.ts'

type Props = { session: Session; from: string; props: PropsOf<'Dialog'>; close: (() => void) | undefined; children: ReactNode }

export function RemoteDialog({ session, from, props, close, children }: Props) {
  const [dismissed, setDismissed] = useState<number | null>(null)
  return (
    <Dialog
      open={props.open && (dismissed === null || session.sequence() > dismissed)}
      onOpenChange={(open) => {
        if (open) return
        close?.()
        setDismissed(session.sequence())
      }}
      title={props.title}
      description={props.description}
      note={from}
    >
      <div className={cn('flex min-w-0 flex-col gap-3', LINES_TOUCH)}>{children}</div>
    </Dialog>
  )
}
