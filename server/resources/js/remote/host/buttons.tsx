import { useSyncExternalStore } from 'react'
import { Button } from '@/ui/Button'
import { targetOf } from '@/ui/dom/outside'
import { linkOf } from './linkOf.ts'
import { sends, type PartProps } from './part.ts'

export function RemoteButton({ session, node, children }: PartProps<'Button'>) {
  const { props } = node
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
    <Button {...shared} aria-expanded={props.expanded} type={props.type} disabled={disabled} onClick={sends(session, node)('press')}>
      {children}
    </Button>
  )
}
