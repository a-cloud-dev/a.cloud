import { Fragment, useState } from 'react'
import { router } from '@inertiajs/react'
import type { InvitationView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { useIsNarrowTable } from '@/ui/hooks/useMediaQuery'
import { ConfirmRow } from '@/ui/InlineConfirm'
import { Empty } from '@/ui/Empty'
import { Card } from '@/ui/Card'
import { HOVER_ACTION, ROW_CLASS } from '@/ui/Toolbar'
import { ActionCell, ActionHead, Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/ui/Table'
import { BanIcon, MailPlusIcon } from 'lucide-react'

type Props = { invitations: InvitationView[]; onInvite: () => void }

export function Invitations({ invitations, onInvite }: Props) {
  const t = useT()
  const format = useFormat()
  const narrow = useIsNarrowTable()
  const [revoking, setRevoking] = useState<InvitationView | null>(null)
  if (invitations.length === 0) {
    return (
      <Empty
        layout="note"
        title={t('admin.invite.empty.title')}
        action={
          <Button variant="filled" icon={MailPlusIcon} onClick={onInvite}>
            {t('admin.users.invite')}
          </Button>
        }
      >
        {t('admin.invite.empty.body')}
      </Empty>
    )
  }
  return (
    <>
      <p className="mb-2 text-sm text-muted-foreground">{t('admin.invite.pendingLead')}</p>
      <Card flush>
        <Table aria-label={t('admin.invite.pending')}>
          <TableHeader>
            <TableRow>
              <TableHead>{t('admin.invite.col.person')}</TableHead>
              <TableHead className="hidden md:table-cell">{t('admin.invite.col.groups')}</TableHead>
              <TableHead>{t('admin.invite.col.expires')}</TableHead>
              <ActionHead />
            </TableRow>
          </TableHeader>
          <TableBody>
            {invitations.map((invitation) => (
              <Fragment key={invitation.id}>
              <TableRow data-row tabIndex={-1} className={ROW_CLASS}>
                <TableCell>
                  <p className="truncate text-base">{invitation.displayName || invitation.email}</p>
                  {invitation.displayName ? <p className="truncate text-sm text-muted-foreground">{invitation.email}</p> : null}
                </TableCell>
                <TableCell className="hidden text-muted-foreground md:table-cell">{invitation.groups.join(', ')}</TableCell>
                <TableCell className="text-muted-foreground">{format.date(invitation.expiresAt)}</TableCell>
                <ActionCell className="w-32 text-right">
                  <div className={HOVER_ACTION}>
                    {narrow ? (
                      <IconButton icon={BanIcon} label={t('admin.invite.revoke')} onClick={() => setRevoking(invitation)} />
                    ) : (
                      <Button variant="quiet" compact icon={BanIcon} onClick={() => setRevoking(invitation)}>
                        {t('admin.invite.revoke')}
                      </Button>
                    )}
                  </div>
                </ActionCell>
              </TableRow>
              {revoking?.id === invitation.id ? (
                <ConfirmRow
                  columns={4}
                  title={t('admin.invite.revokeTitle', { email: invitation.email })}
                  description={t('admin.invite.revokeBody')}
                  confirmLabel={t('admin.invite.revoke')}
                  cancelLabel={t('common.cancel')}
                  onCancel={() => setRevoking(null)}
                  onConfirm={() => {
                    router.delete(`/admin/invitations/${invitation.id}`, { preserveScroll: true, preserveState: true, only: ['invitations'] })
                    setRevoking(null)
                  }}
                />
              ) : null}
              </Fragment>
            ))}
          </TableBody>
        </Table>
      </Card>
    </>
  )
}
