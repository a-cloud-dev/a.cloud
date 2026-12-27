import { useState } from 'react'
import { useT } from '@/i18n'
import { cn } from '@/ui/cn'
import { Dialog } from '@/ui/Dialog'
import { LINES_TOUCH } from '@/ui/lineField'
import { isHome } from './home.ts'
import { sends, type PartProps } from './part.ts'

export function RemoteDialog({ session, node, children }: PartProps<'Dialog'>) {
  const t = useT()
  const { props } = node
  const [dismissed, setDismissed] = useState<number | null>(null)
  return (
    <Dialog
      open={props.open && (dismissed === null || session.sequence() > dismissed)}
      onClose={() => {
        sends(session, node)('close')?.()
        setDismissed(session.sequence())
      }}
      title={props.title}
      description={props.description}
      note={isHome(session.plugin) ? undefined : t('plugin.from', { name: session.plugin.name })}
    >
      <div className={cn('flex min-w-0 flex-col gap-3', LINES_TOUCH)}>{children}</div>
    </Dialog>
  )
}
