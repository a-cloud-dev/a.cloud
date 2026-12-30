import { useId, useState, type FormEvent } from 'react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { cn } from '@/ui/cn'
import { Dialog } from '@/ui/Dialog'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { LINES_TOUCH } from '@/ui/lineField'
import { hasOwnFoot } from './footed.tsx'
import { onlySays } from './onlySays.ts'
import { sends, useTree, type PartProps } from './part.ts'

export function RemoteDialog({ session, node, children }: PartProps<'Dialog'>) {
  const t = useT()
  const { props } = node
  const phone = useIsPhone()
  const [dismissed, setDismissed] = useState<number | null>(null)
  const form = useId()
  const saysOnly = onlySays(useTree(session), node.children)
  const { confirm, cancel } = props
  const closes = cancel !== undefined || !hasOwnFoot(session, node.children)
  const body = cn('flex min-w-0 flex-col gap-3', LINES_TOUCH)
  const isEmpty = node.children.length === 0
  const run = () => {
    if (!confirm?.disabled && session.uploads.count() === 0) sends(session, node)('confirm')?.()
  }
  const close = () => {
    sends(session, node)('close')?.()
    setDismissed(session.sequence())
  }
  const submit = (event: FormEvent) => {
    if (event.target !== event.currentTarget) return
    event.preventDefault()
    event.stopPropagation()
    run()
  }
  const held = confirm ? <form id={form} noValidate onSubmit={submit} className={body}>{children}</form> : <div className={body}>{children}</div>
  return (
    <Dialog
      focusFirstField={phone && !saysOnly && !isEmpty ? 'asked' : true}
      open={props.open && (dismissed === null || session.sequence() > dismissed)}
      onClose={close}
      title={props.title}
      description={props.description}
      note={t('plugin.from', { name: session.plugin.name })}
      actions={closes ? <Button variant={saysOnly ? 'filled' : undefined} onClick={close}>{cancel ?? t('common.close')}</Button> : undefined}
      confirm={confirm && { ...confirm, cancel, ...(isEmpty ? { run } : { form }) }}
    >
      {isEmpty ? null : held}
    </Dialog>
  )
}
