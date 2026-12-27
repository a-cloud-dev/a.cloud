import { useId, useState, type FormEvent } from 'react'
import { useT } from '@/i18n'
import { cn } from '@/ui/cn'
import { Dialog } from '@/ui/Dialog'
import { LINES_TOUCH } from '@/ui/lineField'
import { sends, type PartProps } from './part.ts'

export function RemoteDialog({ session, node, children }: PartProps<'Dialog'>) {
  const t = useT()
  const { props } = node
  const [dismissed, setDismissed] = useState<number | null>(null)
  const form = useId()
  const { confirm } = props
  const body = cn('flex min-w-0 flex-col gap-3', LINES_TOUCH)
  const isEmpty = node.children.length === 0
  const run = () => {
    if (!confirm?.disabled && session.uploads.count() === 0) sends(session, node)('confirm')?.()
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
      open={props.open && (dismissed === null || session.sequence() > dismissed)}
      onClose={() => {
        sends(session, node)('close')?.()
        setDismissed(session.sequence())
      }}
      title={props.title}
      description={props.description}
      note={t('plugin.from', { name: session.plugin.name })}
      confirm={confirm && { ...confirm, ...(isEmpty ? { run } : { form }) }}
    >
      {isEmpty ? null : held}
    </Dialog>
  )
}
