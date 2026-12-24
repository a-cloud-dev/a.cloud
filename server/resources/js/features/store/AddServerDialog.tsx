import { useForm } from '@inertiajs/react'
import type { FormEvent } from 'react'
import type { AdminServerNeedView, AdminServerView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { Disclosure } from '@/ui/Disclosure'
import { Switch, TextareaField, TextField } from '@/ui/Fields'
import { SettingRow } from '@/ui/SettingRow'
import { addressOf, isEntered } from './serverState'

const FORM = 'add-server'

export function AddServerDialog({ id, need, entered, onClose }: { id: string; need: AdminServerNeedView; entered: readonly AdminServerView[]; onClose: () => void }) {
  const t = useT()
  const { data, setData, put, transform, processing, errors } = useForm({ host: '', port: '443', inNetwork: false, ca: '', value: '' })
  const taken = isEntered(entered, data.host, data.port)
  const save = (event: FormEvent) => {
    event.preventDefault()
    if (taken) return
    transform((typed) => ({ need: need.name, host: typed.host, port: Number(typed.port), inNetwork: typed.inNetwork, ca: typed.ca || null }))
    put(addressOf(id), { preserveScroll: true, onSuccess: onClose })
  }
  const replaces = !need.many && need.entries.length > 0
  return (
    <Dialog
      open
      onOpenChange={(open) => (open ? undefined : onClose())}
      title={t('store.servers.add')}
      description={replaces ? t('store.servers.replaces') : undefined}
      fullOnPhone
      actions={
        <>
          <Button onClick={onClose}>{t('store.servers.cancel')}</Button>
          <Button type="submit" form={FORM} variant="filled" disabled={processing || data.host === '' || taken}>
            {t('store.servers.add')}
          </Button>
        </>
      }
    >
      <form id={FORM} onSubmit={save} className="grid gap-3">
        <div className="grid gap-3 sm:grid-cols-3">
          <div className="sm:col-span-2">
            <TextField label={t('store.servers.host')} placeholder="server.example.org" value={data.host} error={taken ? t('store.servers.already') : (errors.host ?? errors.value)} onChange={(event) => setData('host', event.target.value)} />
          </div>
          <TextField label={t('store.servers.port')} inputMode="numeric" value={data.port} error={errors.port} onChange={(event) => setData('port', event.target.value)} />
        </div>
        <SettingRow title={t('store.servers.inMyNetwork')} description={t('store.servers.inMyNetworkHint')}>
          <Switch label={t('store.servers.inMyNetwork')} checked={data.inNetwork} onChange={(inNetwork) => setData('inNetwork', inNetwork)} />
        </SettingRow>
        <Disclosure title={t('store.servers.ownCertificate')}>
          <TextareaField label={t('store.servers.authority')} value={data.ca} onChange={(event) => setData('ca', event.target.value)} />
        </Disclosure>
      </form>
    </Dialog>
  )
}
