import { LinkIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { AccessEntries } from './access/AccessEntries'
import { AddAccess } from './access/AddAccess'
import { LinkAccess } from './access/LinkAccess'
import type { AccessDialogProps } from './access/types'
import { Button } from './Button'
import { Dialog } from './Dialog'

export type { AccessDialogProps, AccessEntry, AccessLink, AccessLinkChange, AccessPicture, AccessRole, AccessTarget } from './access/types'

function Content(props: AccessDialogProps) {
  const t = useT()
  const { state, link, onLink } = props
  const loading = state === 'loading'
  return (
    <div className="flex flex-col gap-4">
      <AddAccess {...props} />
      {loading ? <p className="py-4 text-sm text-muted-foreground">{t('common.loading')}</p> : <AccessEntries {...props} />}
      {!loading && link && onLink ? <LinkAccess link={link} roles={props.roles} locale={props.locale} onChange={onLink} /> : null}
    </div>
  )
}

export function AccessDialog(props: AccessDialogProps) {
  const t = useT()
  const { onClose, onCopyLink } = props
  const done = (
    <Button variant="filled" onClick={onClose}>
      {t('share.done')}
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
        onCopyLink ? (
          <div className="flex w-full items-center">
            <Button variant="outlined" icon={LinkIcon} onClick={onCopyLink}>
              {t('share.copyLink')}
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
