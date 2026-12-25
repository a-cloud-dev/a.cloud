import { useSyncExternalStore, type ReactNode } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { Button } from '@/ui/Button'
import { targetOf } from '@/ui/hooks/outside'
import { linkOf } from './linkOf.ts'
import type { Session } from './session.ts'

type Props = { session: Session; props: PropsOf<'Button'>; press: (() => void) | undefined; children: ReactNode }

export function RemoteButton({ session, props, press, children }: Props) {
  const uploading = useSyncExternalStore(session.uploads.subscribe, session.uploads.count) > 0
  const variant = props.variant ?? 'outlined'
  const disabled = props.disabled || (uploading && variant !== 'text')
  const href = disabled ? null : linkOf(session, props.to)
  const shared = { variant, className: props.stretch ? 'w-full' : 'w-fit' }
  if (href !== null)
    return (
      <Button {...shared} href={href} target={targetOf(href)}>
        {children}
      </Button>
    )
  return (
    <Button {...shared} type={props.type} disabled={disabled} onClick={press}>
      {children}
    </Button>
  )
}
