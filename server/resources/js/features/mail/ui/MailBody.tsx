import { useState } from 'react'
import type { MailBody as Body, MailRef } from '@/types/api'
import { RichDocument } from '@/ui/RichDocument'
import { useMailT } from '../messages'

export function MailBody({ body, message }: { body: Body; message: MailRef }) {
  const t = useMailT()
  const [shown, setShown] = useState(false)
  return (
    <RichDocument
      blocks={body.blocks}
      images={{ count: body.remoteImages, shown, proxy: `/mail/messages/${message.mailboxId}/${message.uid}/remote` }}
      onShowRemote={() => setShown(true)}
      texts={{ hidden: t('mail.images.blocked'), show: t('mail.images.show'), cut: t('mail.body.cut') }}
    />
  )
}
