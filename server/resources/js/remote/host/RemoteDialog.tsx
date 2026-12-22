import { useState, type ReactNode } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { Dialog } from '@/ui/Dialog'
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
      description={props.description ? `${from}. ${props.description}` : from}
    >
      <div className="flex min-w-0 flex-col gap-3">{children}</div>
    </Dialog>
  )
}
