import { useState } from 'react'
import { router } from '@inertiajs/react'
import { httpApi } from '@/http/client'
import type { MailAddressView, MailDomainSetup, MailDomainView, MailRelayView, Person } from '@/types/api'
import { useT } from '@/i18n'
import { failureText } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { Empty } from '@/ui/Empty'
import { Page } from '@/ui/Page'
import { Toolbar } from '@/ui/Toolbar'
import { useListKeys } from '@/ui/hooks/useListKeys'
import { Card } from '@/ui/Card'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { AddressesCard } from './AddressesCard'
import { AddDomainDialog } from './AddDomainDialog'
import { DomainDialog } from './DomainDialog'
import { DomainsTable, type DomainAction } from './DomainsTable'
import { MailGuide } from './MailGuide'
import { RelayCard } from './RelayCard'
import { PlusIcon } from 'lucide-react'

const CONFIRMED = { remove: 'admin.mail.removed', removeKey: 'admin.mail.keyRemoved', rotate: 'admin.mail.keyRotated' } as const

const CONFIRM_TEXT = {
  remove: { title: 'admin.mail.removeTitle', body: 'admin.mail.removeBody', action: 'admin.mail.remove' },
  removeKey: { title: 'admin.mail.removeKeyTitle', body: 'admin.mail.removeKeyBody', action: 'admin.mail.removeKey' },
  rotate: { title: 'admin.mail.rotateKeyTitle', body: 'admin.mail.rotateKeyBody', action: 'admin.mail.rotateKey' },
} as const

type Dialog = { kind: 'add' } | { kind: 'records'; setup: MailDomainSetup } | { kind: 'remove' | 'removeKey' | 'rotate'; domain: MailDomainView } | null

type Props = { domains: MailDomainView[]; addresses: MailAddressView[]; people: Person[]; focus: number | null; relay: MailRelayView | null }

export function MailView({ domains, addresses, people, focus, relay }: Props) {
  const t = useT()
  const [dialog, setDialog] = useState<Dialog>(null)
  useListKeys()
  async function run(task: () => Promise<void>, done?: string): Promise<void> {
    try {
      await task()
      router.reload({ only: ['domains'] })
      if (done) notify(done)
    } catch (failure) {
      notifyError(failureText(t, failure))
    }
  }
  const act = (domain: MailDomainView, action: DomainAction) => {
    if (action === 'records') return run(async () => setDialog({ kind: 'records', setup: await httpApi.mailRecords(domain.id) }))
    if (action === 'generate') return run(async () => setDialog({ kind: 'records', setup: await httpApi.generateDkim(domain.id) }), t('admin.mail.keyCreated'))
    setDialog({ kind: action, domain })
    return Promise.resolve()
  }
  const confirm = (domain: MailDomainView, kind: 'remove' | 'removeKey' | 'rotate') =>
    run(async () => {
      if (kind === 'rotate') {
        setDialog({ kind: 'records', setup: await httpApi.generateDkim(domain.id) })
        return
      }
      await (kind === 'remove' ? httpApi.removeMailDomain(domain.id) : httpApi.removeDkim(domain.id))
      setDialog(null)
    }, CONFIRMED[kind] && t(CONFIRMED[kind]))
  const add = (
    <Button variant="filled" icon={PlusIcon} onClick={() => setDialog({ kind: 'add' })}>
      {t('admin.mail.add')}
    </Button>
  )
  return (
    <Page title={t('admin.mail.title')} lead={t('admin.mail.lead')}>
      <Toolbar label={t('admin.mail.title')} end={add}>
        <span className="text-sm text-muted-foreground">{t.plural('admin.mail.count', domains.length)}</span>
      </Toolbar>
      <div className="grid gap-4">
        {domains.length === 0 ? (
          <Empty layout="note" title={t('admin.mail.empty')} action={add}>
            {t('admin.mail.emptyBody')}
          </Empty>
        ) : (
          <Card flush>
      {dialog?.kind === 'remove' || dialog?.kind === 'removeKey' || dialog?.kind === 'rotate' ? (
        <InlineConfirm
          title={t(CONFIRM_TEXT[dialog.kind].title, { name: dialog.domain.name })}
          description={t(CONFIRM_TEXT[dialog.kind].body)}
          confirmLabel={t(CONFIRM_TEXT[dialog.kind].action)}
          cancelLabel={t('common.cancel')}
          onConfirm={() => void confirm(dialog.domain, dialog.kind)}
          onCancel={() => setDialog(null)}
        />
      ) : null}
            <DomainsTable domains={domains} onEnable={(domain, enabled) => run(async () => void (await httpApi.setMailDomainEnabled(domain.id, enabled)))} onAction={act} />
          </Card>
        )}
        <AddressesCard addresses={addresses} domains={domains} people={people} focus={focus} />
        <RelayCard relay={relay} />
        <MailGuide />
      </div>
      {dialog?.kind === 'add' ? <AddDomainDialog onClose={() => setDialog(null)} /> : null}
      {dialog?.kind === 'records' ? <DomainDialog key={dialog.setup.domain.id} setup={dialog.setup} onClose={() => setDialog(null)} /> : null}
    </Page>
  )
}
