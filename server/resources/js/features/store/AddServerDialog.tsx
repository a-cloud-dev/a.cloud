import { useState } from 'react'
import type { AdminServerNeedView, AdminServerView } from '@/types/api'
import { useT } from '@/i18n'
import { Disclosure } from '@/ui/Disclosure'
import { Switch, TextareaField, TextField } from '@/ui/Fields'
import { FormDialog } from '@/ui/FormDialog'
import { SettingRow } from '@/ui/SettingRow'
import { addressOf, isEntered } from './serverState'

const EMPTY = { host: '', port: '443', inNetwork: false, ca: '' }

export function AddServerDialog({ id, need, entered, onClose }: { id: string; need: AdminServerNeedView; entered: readonly AdminServerView[]; onClose: () => void }) {
  const t = useT()
  const [typed, setTyped] = useState(EMPTY)
  const patch = (next: Partial<typeof EMPTY>) => setTyped({ ...typed, ...next })
  const taken = isEntered(entered, typed.host, typed.port)
  const replaces = !need.many && need.entries.length > 0
  return (
    <FormDialog
      title={t('store.servers.add')}
      description={replaces ? t('store.servers.replaces') : undefined}
      submit={t('store.servers.add')}
      ready={typed.host !== '' && !taken}
      action={addressOf(id)}
      method="put"
      transform={() => ({ need: need.name, host: typed.host, port: Number(typed.port), inNetwork: typed.inNetwork, ca: typed.ca || null })}
      fullOnPhone
      onClose={onClose}
    >
      {(error) => (
        <div className="grid gap-3 pb-1">
          <div className="grid gap-3 sm:grid-cols-3">
            <div className="sm:col-span-2">
              <TextField label={t('store.servers.host')} placeholder="server.example.org" value={typed.host} error={taken ? t('store.servers.already') : (error('host') ?? error('value'))} onChange={(event) => patch({ host: event.target.value })} />
            </div>
            <TextField label={t('store.servers.port')} inputMode="numeric" value={typed.port} error={error('port')} onChange={(event) => patch({ port: event.target.value })} />
          </div>
          <SettingRow title={t('store.servers.inMyNetwork')} description={t('store.servers.inMyNetworkHint')}>
            <Switch label={t('store.servers.inMyNetwork')} checked={typed.inNetwork} onChange={(inNetwork) => patch({ inNetwork })} />
          </SettingRow>
          <Disclosure title={t('store.servers.ownCertificate')}>
            <TextareaField label={t('store.servers.authority')} value={typed.ca} onChange={(event) => patch({ ca: event.target.value })} />
          </Disclosure>
        </div>
      )}
    </FormDialog>
  )
}
