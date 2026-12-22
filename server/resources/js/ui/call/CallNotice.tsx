import { LoaderCircleIcon, PhoneOffIcon, ScreenShareIcon, TriangleAlertIcon } from 'lucide-react'
import { Button } from '../Button'
import { Icon } from '../Icon'
import type { CallLabels, CallStatus } from './types'

const COVER = 'absolute inset-0 z-30 flex flex-col items-center justify-center gap-3 bg-background px-6 text-center'

type Props = { status: CallStatus; title: string; labels: CallLabels; onRetry: () => void; onBack: () => void }

export function CallCover({ status, title, labels, onRetry, onBack }: Props) {
  if (status === 'connected' || status === 'reconnecting') return null
  if (status === 'connecting') {
    return (
      <div className={COVER} role="status">
        <Icon icon={LoaderCircleIcon} size={24} className="animate-spin text-muted-foreground" />
        <p className="text-base font-medium">{labels.connecting}</p>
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
      <div className="flex gap-2">
        <Button variant="outlined" onClick={onBack}>
          {labels.back}
        </Button>
        <Button variant="filled" onClick={onRetry}>
          {failed ? labels.retry : labels.rejoin}
        </Button>
      </div>
    </div>
  )
}

export function CallStrips({ status, sharing, labels, onStop }: { status: CallStatus; sharing: boolean; labels: CallLabels; onStop: () => void }) {
  return (
    <>
      {status === 'reconnecting' ? (
        <p role="status" className="flex h-row shrink-0 items-center justify-center gap-2 bg-signal-amber/15 text-sm font-medium">
          <Icon icon={LoaderCircleIcon} size={16} className="animate-spin" />
          {labels.reconnecting}
        </p>
      ) : null}
      {sharing ? (
        <div role="status" className="flex h-row shrink-0 items-center justify-center gap-3 bg-selected text-sm font-medium text-selected-foreground">
          <Icon icon={ScreenShareIcon} size={16} />
          <span className="truncate">{labels.presentingSelf}</span>
          <Button variant="outlined" compact onClick={onStop}>
            {labels.screenOn}
          </Button>
        </div>
      ) : null}
    </>
  )
}
