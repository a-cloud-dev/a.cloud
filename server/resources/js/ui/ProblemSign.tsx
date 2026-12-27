import { useState } from 'react'
import { TriangleAlertIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button, IconButton } from './Button'
import { Popover } from './Popover'

type Props = { name: string; text: string; action?: string; onAction?: () => void }

export function ProblemSign({ name, text, action, onAction }: Props) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const act = () => {
    setOpen(false)
    onAction?.()
  }
  return (
    <Popover label={t('plugin.nav.problem', { name, text })} open={open} onOpenChange={setOpen} size="narrow" padding="roomy" trigger={<IconButton small icon={TriangleAlertIcon} className="text-destructive" label={t('plugin.nav.problem', { name, text })} />}>
      <div className="flex flex-col items-start gap-2 text-sm">
        <p className="m-0">{text}</p>
        {action && onAction ? <Button onClick={act}>{action}</Button> : null}
      </div>
    </Popover>
  )
}
