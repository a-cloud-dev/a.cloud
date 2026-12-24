import { Fragment, useState } from 'react'
import { router } from '@inertiajs/react'
import type { MailAddressView, MailDomainView, Person } from '@/types/api'
import { useT } from '@/i18n'
import { failureText } from '@/i18n/serverErrors'
import { Button, IconButton } from '@/ui/Button'
import { ConfirmRow } from '@/ui/InlineConfirm'
import { Empty } from '@/ui/Empty'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { Card } from '@/ui/Card'
import { Toolbar } from '@/ui/Toolbar'
import { Tag } from '@/ui/kit'
import { ActionCell, ActionHead, Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/ui/Table'
import { AddressDialog } from './AddressDialog'
import { addressApi } from './addressApi'
import { PlusIcon, Trash2Icon } from 'lucide-react'

type Props = { addresses: readonly MailAddressView[]; domains: readonly MailDomainView[]; people: readonly Person[]; focus: number | null }

export function AddressesCard({ addresses, domains, people, focus }: Props) {
  const t = useT()
  const [adding, setAdding] = useState(false)
  const [removing, setRemoving] = useState<MailAddressView | null>(null)
  const shown = focus === null ? addresses : addresses.filter((address) => address.userId === focus)
  const person = people.find((entry) => entry.id === focus) ?? null
  async function remove(address: MailAddressView): Promise<void> {
    try {
      await addressApi.remove(address.id)
      router.reload({ only: ['addresses'] })
      notify(t('admin.mail.address.removed'))
    } catch (failure) {
      notifyError(failureText(t, failure))
    }
    setRemoving(null)
  }
  const add = (
    <Button variant="filled" icon={PlusIcon} disabled={domains.length === 0} onClick={() => setAdding(true)}>
      {t('admin.mail.address.add')}
    </Button>
  )
  return (
    <section aria-label={t('admin.mail.address.title')} className="grid gap-2">
      <Toolbar label={t('admin.mail.address.title')} end={add}>
        <h2 className="text-md font-semibold">{person ? t('admin.mail.address.titleFor', { name: person.displayName }) : t('admin.mail.address.title')}</h2>
        {person ? (
          <Button compact onClick={() => router.get('/admin/mail', {}, { preserveScroll: true })}>
            {t('admin.mail.address.showAll')}
          </Button>
        ) : null}
      </Toolbar>
      {shown.length === 0 ? (
        <Empty layout="note" title={t('admin.mail.address.empty')}>{domains.length === 0 ? t('admin.mail.address.needDomain') : t('admin.mail.address.emptyBody')}</Empty>
      ) : (
      <Card flush>
          <Table aria-label={t('admin.mail.address.title')}>
            <TableHeader>
              <TableRow>
                <TableHead>{t('admin.mail.address.address')}</TableHead>
                <TableHead>{t('admin.mail.address.person')}</TableHead>
                <TableHead>{t('admin.mail.address.kind')}</TableHead>
                <ActionHead />
              </TableRow>
            </TableHeader>
            <TableBody>
              {shown.map((address) => (
                <Fragment key={address.id}>
                <TableRow>
                  <TableCell className="text-base">{address.address}</TableCell>
                  <TableCell className="text-muted-foreground">{address.userName}</TableCell>
                  <TableCell>{address.kind === 'primary' ? <Tag strong>{t('admin.mail.address.primary')}</Tag> : <Tag>{t('admin.mail.address.alias')}</Tag>}</TableCell>
                  <ActionCell className="w-12 text-right">
                    <IconButton small icon={Trash2Icon} label={t('admin.mail.address.remove', { address: address.address })} onClick={() => setRemoving(address)} />
                  </ActionCell>
                </TableRow>
                {removing?.id === address.id ? (
                  <ConfirmRow
                    columns={4}
                    title={t('admin.mail.address.removeTitle', { address: address.address })}
                    description={t('admin.mail.address.removeBody')}
                    confirmLabel={t('admin.mail.address.removeConfirm')}
                    cancelLabel={t('common.cancel')}
                    onConfirm={() => void remove(address)}
                    onCancel={() => setRemoving(null)}
                  />
                ) : null}
                </Fragment>
              ))}
            </TableBody>
          </Table>
        </Card>
      )}
      {adding ? <AddressDialog domains={domains} people={people} fixed={person} onClose={() => setAdding(false)} /> : null}
    </section>
  )
}
