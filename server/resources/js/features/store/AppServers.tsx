import { router } from '@inertiajs/react'
import { useState } from 'react'
import type { AdminServerNeedView, AdminServerView } from '@/types/api'
import { useT } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { ConfirmDialog } from '@/ui/ConfirmDialog'
import { Empty } from '@/ui/Empty'
import { Item, List } from '@/ui/List'
import { StatusChip } from '@/ui/kit/StatusChip'
import { closes } from '@/ui/closes'
import { Trash2Icon } from 'lucide-react'
import { AddServerDialog } from './AddServerDialog'
import { addressOf, nameOf, problemOf } from './serverState'

type RowProps = { id: string; server: AdminServerView; readOnly: boolean }

function Where({ server }: { server: AdminServerView }) {
  const t = useT()
  const problem = problemOf(server)
  return (
    <>
      {problem ? <StatusChip label={t('store.servers.cannot')} tone="warning" /> : null}
      {server.inNetwork ? <StatusChip label={t('store.servers.inside')} tone="neutral" /> : null}
      {!problem && !server.inNetwork ? <StatusChip label={t('store.servers.internet')} tone="neutral" /> : null}
    </>
  )
}

function Row({ id, server, readOnly }: RowProps) {
  const t = useT()
  const [asking, setAsking] = useState<'remove' | 'allow' | null>(null)
  const name = nameOf(server)
  const problem = problemOf(server)
  const close = () => setAsking(closes(asking))
  const remove = () => router.delete(addressOf(id), { data: { host: server.host, port: server.port }, preserveScroll: true, onFinish: close })
  const allow = () => router.put(`${addressOf(id)}/network`, { host: server.host, port: server.port }, { preserveScroll: true, onFinish: close })
  const found = server.addresses.join(', ')
  const details = [found, server.hasOwnAuthority ? t('store.servers.ownAuthority') : ''].filter(Boolean).join(' · ')
  return (
    <>
      <Item
        title={
          <span className="wrap-anywhere">
            {server.host}
            <wbr />
            {name.slice(server.host.length)}
          </span>
        }
        description={details || undefined}
        trailing={
          <>
            <Where server={server} />
            {readOnly ? null : <IconButton icon={Trash2Icon} label={`${t('store.servers.remove')}: ${name}`} onClick={() => setAsking('remove')} />}
          </>
        }
        below={
          problem ? (
            <div className="flex flex-wrap items-center justify-between gap-2 px-3 py-2">
              <p className="text-sm">{t(`store.servers.${problem}`)}</p>
              {problem === 'refused' && !readOnly ? (
                <Button variant="outlined" onClick={() => setAsking('allow')}>
                  {t('store.servers.allow')}
                </Button>
              ) : null}
            </div>
          ) : undefined
        }
      />
      {asking === 'remove' ? <ConfirmDialog title={t('store.servers.removeTitle', { name })} description={t('store.servers.removeHint')} confirmLabel={t('store.servers.remove')} onConfirm={remove} onCancel={close} /> : null}
      {asking === 'allow' ? <ConfirmDialog danger={false} title={t('store.servers.allowTitle', { name })} description={t('store.servers.allowHint', { address: found })} confirmLabel={t('store.servers.allow')} onConfirm={allow} onCancel={close} /> : null}
    </>
  )
}

function Need({ id, need, entered, readOnly }: { id: string; need: AdminServerNeedView; entered: readonly AdminServerView[]; readOnly: boolean }) {
  const t = useT()
  const [adding, setAdding] = useState(false)
  const empty = need.entries.length === 0
  const add = readOnly ? undefined : (
    <Button variant={empty ? 'filled' : 'outlined'} onClick={() => setAdding(true)}>
      {t(!empty && !need.many ? 'store.servers.change' : 'store.servers.add')}
    </Button>
  )
  return (
    <section aria-label={need.why} className="grid min-w-0 grid-cols-1 gap-2">
      <header className="flex min-h-control flex-wrap items-center justify-between gap-2">
        <h2 className="min-w-0 grow basis-48 text-sm font-semibold">{need.why}</h2>
        {empty ? null : add}
      </header>
      {empty ? (
        <Empty layout="note" title={t('store.servers.none')} action={add} />
      ) : (
        <List label={need.why}>
          {need.entries.map((server) => (
            <Row key={nameOf(server)} id={id} server={server} readOnly={readOnly} />
          ))}
        </List>
      )}
      {adding ? <AddServerDialog id={id} need={need} entered={entered} onClose={() => setAdding(false)} /> : null}
    </section>
  )
}

export function AppServers({ id, needs, readOnly = false }: { id: string; needs: readonly AdminServerNeedView[]; readOnly?: boolean }) {
  const entered = needs.flatMap((need) => need.entries)
  return (
    <div className="grid grid-cols-1 gap-6">
      {needs.map((need) => (
        <Need key={need.name} id={id} need={need} entered={entered} readOnly={readOnly} />
      ))}
    </div>
  )
}
