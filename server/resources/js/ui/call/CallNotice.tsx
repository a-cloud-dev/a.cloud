import { LoaderCircleIcon, PhoneOffIcon, TriangleAlertIcon } from 'lucide-react'
import { Button } from '../Button'
import { Icon } from '../Icon'
import type { CallLabels, CallStatus } from './types'

const COVER = 'absolute inset-0 z-10 grid place-content-center place-items-center gap-3 bg-background text-center'

type Props = { status: CallStatus; title: string; labels: CallLabels; onRetry: () => void; onBack: () => void }

export function CallCover({ status, title, labels, onRetry, onBack }: Props) {
  if (status === 'connected') return null
  if (status === 'connecting' || status === 'reconnecting') {
    return (
      <div className={COVER} role="status">
        <Icon icon={LoaderCircleIcon} size={24} className="animate-spin text-muted-foreground" />
        <p className="text-base font-medium">{status === 'connecting' ? labels.connecting : labels.reconnecting}</p>
        <p className="text-sm text-muted-foreground">{title}</p>
      </div>
    )
  }
  const failed = status === 'failed'
  return (
    <div className={COVER} role="alert">
      <Icon icon={failed ? TriangleAlertIcon : PhoneOffIcon} size={24} className="text-muted-foreground" />
      <p className="text-base font-medium">{failed ? labels.failedTitle : labels.ended}</p>
      {failed ? <p className="max-w-80 text-sm text-muted-foreground">{labels.failed}</p> : null}
      <Button variant="filled" onClick={onRetry}>
        {failed ? labels.retry : labels.rejoin}
      </Button>
      <Button variant="text" onClick={onBack}>
        {labels.back}
      </Button>
    </div>
  )
}

export function CallLine({ status, labels, onRetry, onBack }: Omit<Props, 'title'>) {
  if (status === 'connected') return null
  if (status === 'connecting' || status === 'reconnecting') {
    return (
      <p role="status" className="px-4 pb-2 text-center text-sm text-muted-foreground">
        {status === 'connecting' ? labels.connecting : labels.reconnecting}
      </p>
    )
  }
  return (
    <div role="alert" className="flex items-center justify-center gap-2 pb-2 text-sm">
      <span>{status === 'failed' ? labels.failed : labels.ended}</span>
      <Button variant="filled" compact onClick={onRetry}>
        {status === 'failed' ? labels.retry : labels.rejoin}
      </Button>
      <Button variant="text" compact onClick={onBack}>
        {labels.back}
      </Button>
    </div>
  )
}
