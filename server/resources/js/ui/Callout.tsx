import type { ReactNode } from 'react'
import { CircleCheckIcon, InfoIcon, TriangleAlertIcon } from 'lucide-react'
import { Icon } from './Icon'
import { cn } from './shadcn/utils'
import { WarningSign } from './WarningSign'

type Props = { tone?: 'info' | 'success' | 'warning' | 'danger'; title?: string; className?: string; action?: ReactNode; children: ReactNode }

export function Callout({ tone = 'info', title, className, action, children }: Props) {
  const alert = tone === 'warning' || tone === 'danger'
  return (
    <div data-slot="callout" role={alert ? 'alert' : 'note'} className={cn('flex gap-3 rounded-md border bg-sidebar p-3 text-sm', tone === 'danger' ? 'border-destructive' : 'border-border', className)}>
      <span className={cn('mt-0.5 shrink-0', tone === 'danger' ? 'text-destructive' : tone === 'success' ? 'text-signal-green' : 'text-muted-foreground')}>
        {tone === 'warning' ? <WarningSign /> : <Icon icon={alert ? TriangleAlertIcon : tone === 'success' ? CircleCheckIcon : InfoIcon} size={16} />}
      </span>
      <div className="grid min-w-0 flex-1 gap-0.5">
        {title ? <p className="font-medium">{title}</p> : null}
        <div className="flex flex-col items-start gap-2 text-muted-foreground *:max-w-full">{children}</div>
      </div>
      {action ? <div className="shrink-0">{action}</div> : null}
    </div>
  )
}
