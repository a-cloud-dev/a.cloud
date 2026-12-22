import type { ReactNode } from 'react'
import { PencilIcon, ReplyIcon, RotateCcwIcon, XIcon } from 'lucide-react'
import { IconButton } from '../Button'
import { Icon } from '../Icon'
import type { InputAttachment, InputContext, InputProgress } from './types'

const ICONS = { reply: ReplyIcon, edit: PencilIcon }

function Strip({ role, children }: { role?: 'alert' | 'status'; children: ReactNode }) {
  return (
    <div role={role} className="flex h-dense items-center gap-2 border-b border-border px-3 text-sm">
      {children}
    </div>
  )
}

export function ContextStrip({ context, onClear }: { context: InputContext; onClear: () => void }) {
  return (
    <div className="flex h-dense items-center gap-2 border-b border-border px-3 text-sm text-muted-foreground">
      <Icon icon={ICONS[context.icon]} size={14} />
      <span className="shrink-0 font-medium">{context.text}</span>
      <span className="min-w-0 flex-1 truncate">{context.detail}</span>
      <IconButton small icon={XIcon} label={context.clearLabel} onClick={onClear} />
    </div>
  )
}

export function AttachmentStrip({ attachment }: { attachment: InputAttachment }) {
  return (
    <Strip>
      <span className="min-w-0 truncate font-medium">{attachment.name}</span>
      <span className="shrink-0 text-xs text-muted-foreground">{attachment.detail}</span>
      <span className="flex-1" />
      <IconButton small icon={XIcon} label={attachment.removeLabel} onClick={attachment.onRemove} />
    </Strip>
  )
}

export function ProgressStrip({ progress }: { progress: InputProgress }) {
  const failed = progress.state === 'failed'
  return (
    <Strip role={failed ? 'alert' : 'status'}>
      <span className={failed ? 'min-w-0 truncate text-destructive' : 'min-w-0 truncate text-muted-foreground'}>{progress.text}</span>
      <span className="flex-1" />
      {failed ? <IconButton small icon={RotateCcwIcon} label={progress.retryLabel} onClick={progress.onRetry} /> : null}
      <IconButton small icon={XIcon} label={progress.cancelLabel} onClick={progress.onCancel} />
    </Strip>
  )
}
