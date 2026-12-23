import { useSyncExternalStore, type ReactNode } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { Button } from '@/ui/Button'
import type { Session } from './session.ts'

type Props = { session: Session; props: PropsOf<'Button'>; press: (() => void) | undefined; children: ReactNode }

export function RemoteButton({ session, props, press, children }: Props) {
  const uploading = useSyncExternalStore(session.uploads.subscribe, session.uploads.count) > 0
  const variant = props.variant ?? 'outlined'
  return (
    <Button variant={variant} type={props.type} disabled={props.disabled || (uploading && variant !== 'text')} className={props.stretch ? 'w-full' : 'w-fit'} onClick={press}>
      {children}
    </Button>
  )
}
