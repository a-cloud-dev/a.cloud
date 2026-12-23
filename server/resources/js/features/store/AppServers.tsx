import { router, useForm } from '@inertiajs/react'
import { useState, type FormEvent } from 'react'
import type { AdminServerNeedView, AdminServerView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Switch, TextareaField, TextField } from '@/ui/Fields'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { Section } from '@/ui/Section'
import { SettingRow } from '@/ui/SettingRow'
import { StatusChip } from '@/ui/kit/StatusChip'

function addressOf(id: string): string {
  return `/admin/plugins/${encodeURIComponent(id)}/component-servers`
}

function warningFor(server: AdminServerView) {
  if (server.reach === 'internet') return null
  if (server.reach === 'never') return { title: 'store.servers.neverTitle', body: 'store.servers.never' } as const
  if (server.reach === 'unresolved') return { title: 'store.servers.unresolvedTitle', body: 'store.servers.unresolved' } as const
  return { title: 'store.servers.privateTitle', body: server.inNetwork ? 'store.servers.privateInside' : 'store.servers.privateRefused' } as const
}

function Address({ server }: { server: AdminServerView }) {
  const t = useT()
  const warning = warningFor(server)
  return (
    <>
      {server.addresses.length > 0 ? <p className="text-sm break-all">{t('store.servers.address', { addresses: server.addresses.join(', ') })}</p> : null}
      {warning ? (
        <Callout tone="warning" title={t(warning.title)}>
          {t(warning.body)}
        </Callout>
      ) : null}
    </>
  )
}

function Where({ server }: { server: AdminServerView }) {
  const t = useT()
  if (server.inNetwork) return <StatusChip label={t('store.servers.inside')} tone="warning" />
  if (server.reach === 'internet') return <StatusChip label={t('store.servers.internet')} tone="neutral" />
  return null
}

function Entry({ id, why, server }: { id: string; why: string; server: AdminServerView }) {
  const t = useT()
  const [asking, setAsking] = useState(false)
  const address = server.port === 443 ? server.host : `${server.host}:${server.port}`
  const remove = () => router.delete(addressOf(id), { data: { host: server.host, port: server.port }, preserveScroll: true, onFinish: () => setAsking(false) })
  return (
    <Section framed title={address} actions={<Where server={server} />}>
      <p className="text-sm">{why}</p>
      <Address server={server} />
      {server.hasOwnAuthority ? <p className="text-sm text-muted-foreground">{t('store.servers.ownAuthority')}</p> : null}
      {asking ? (
        <InlineConfirm title={t('store.servers.removeTitle', { name: address })} description={t('store.servers.removeHint')} confirmLabel={t('store.servers.remove')} cancelLabel={t('store.servers.cancel')} onConfirm={remove} onCancel={() => setAsking(false)} />
      ) : (
        <div>
          <Button variant="text" aria-label={`${t('store.servers.remove')}: ${address}`} onClick={() => setAsking(true)}>
            {t('store.servers.remove')}
          </Button>
        </div>
      )}
    </Section>
  )
}

function AddServer({ id, need }: { id: string; need: AdminServerNeedView }) {
  const t = useT()
  const { data, setData, put, transform, processing, errors, reset } = useForm({ host: '', port: '443', inNetwork: false, ca: '', value: '' })
  const save = (event: FormEvent) => {
    event.preventDefault()
    transform((typed) => ({ need: need.name, host: typed.host, port: Number(typed.port), inNetwork: typed.inNetwork, ca: typed.ca || null }))
    put(addressOf(id), { preserveScroll: true, onSuccess: () => reset() })
  }
  const replaces = !need.many && need.entries.length > 0
  return (
    <form onSubmit={save} className="grid gap-3">
      <div className="grid gap-3 sm:grid-cols-3">
        <div className="sm:col-span-2">
          <TextField label={t('store.servers.host')} placeholder="server.example.org" value={data.host} error={errors.host ?? errors.value} onChange={(event) => setData('host', event.target.value)} />
        </div>
        <TextField label={t('store.servers.port')} inputMode="numeric" value={data.port} error={errors.port} onChange={(event) => setData('port', event.target.value)} />
      </div>
      <SettingRow title={t('store.servers.inMyNetwork')} description={t('store.servers.inMyNetworkHint')}>
        <Switch label={t('store.servers.inMyNetwork')} checked={data.inNetwork} onChange={(inNetwork) => setData('inNetwork', inNetwork)} />
      </SettingRow>
      <TextareaField label={t('store.servers.authority')} value={data.ca} onChange={(event) => setData('ca', event.target.value)} />
      {replaces ? <p className="text-sm text-muted-foreground">{t('store.servers.replaces')}</p> : null}
      <div>
        <Button type="submit" variant="filled" disabled={processing || data.host === ''}>
          {t('store.servers.allow')}
        </Button>
      </div>
    </form>
  )
}

export function AppServers({ id, needs }: { id: string; needs: readonly AdminServerNeedView[] }) {
  const t = useT()
  return (
    <div className="grid gap-4">
      <p className="text-sm text-muted-foreground">{t('store.servers.intro')}</p>
      {needs.map((need) => (
        <div key={need.name} className="grid gap-3">
          {need.entries.map((server) => (
            <Entry key={`${server.host}:${server.port}`} id={id} why={need.why} server={server} />
          ))}
          <Section framed title={t(need.entries.length === 0 ? 'store.servers.add' : need.many ? 'store.servers.addAnother' : 'store.servers.change')}>
            <p className="text-sm">{need.why}</p>
            <AddServer id={id} need={need} />
          </Section>
        </div>
      ))}
    </div>
  )
}
