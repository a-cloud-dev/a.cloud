import { LinkIcon } from 'lucide-react'
import { AccessEntries, AccessEntriesCompact } from './access/AccessEntries'
import { AddAccess, AddAccessCompact } from './access/AddAccess'
import { LinkAccess } from './access/LinkAccess'
import type { AccessDialogProps } from './access/types'
import { Button } from './Button'
import { Dialog } from './Dialog'

export type { AccessDialogProps, AccessEntry, AccessLabels, AccessLink, AccessLinkChange, AccessLinkLabels, AccessPicture, AccessRole, AccessTarget } from './access/types'

function Content(props: AccessDialogProps) {
  const { state, labels, link, onLink } = props
  if (state === 'denied') return <p role="alert" className="text-sm text-muted-foreground">{labels.denied}</p>
  if (state === 'failed') {
    return (
      <div role="alert" className="flex flex-col items-start gap-2">
        <p className="text-sm text-destructive">{labels.failed}</p>
        {props.onRetry ? <Button variant="outlined" onClick={props.onRetry}>{labels.retry}</Button> : null}
      </div>
    )
  }
  if (props.density === 'compact') {
    return (
      <div className="flex flex-col gap-3">
        <AddAccessCompact {...props} />
        <AccessEntriesCompact {...props} />
      </div>
    )
  }
  const loading = state === 'loading' && labels.loading
  return (
    <div className={labels.people ? 'flex flex-col gap-4' : undefined}>
      <AddAccess {...props} />
      {loading ? <p className="py-4 text-sm text-muted-foreground">{labels.loading}</p> : <AccessEntries {...props} />}
      {!loading && link && labels.link && onLink ? <LinkAccess link={link} labels={labels.link} roleLabel={labels.role} roles={props.roles} locale={props.locale} onChange={onLink} /> : null}
    </div>
  )
}

export function AccessDialog(props: AccessDialogProps) {
  const { labels, onClose, onCopyLink } = props
  const done = (
    <Button variant="filled" onClick={onClose}>
      {labels.done}
    </Button>
  )
  return (
    <Dialog
      open
      onOpenChange={(open) => (open ? undefined : onClose())}
      title={props.title}
      description={props.description}
      width={props.link ? 560 : 520}
      actions={
        onCopyLink && labels.link ? (
          <div className="flex w-full items-center">
            <Button variant="outlined" icon={LinkIcon} onClick={onCopyLink}>
              {labels.link.copy}
            </Button>
            <div className="flex-1" />
            {done}
          </div>
        ) : (
          done
        )
      }
    >
      <Content {...props} />
    </Dialog>
  )
}
