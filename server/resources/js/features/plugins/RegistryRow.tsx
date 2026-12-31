import { useState } from 'react'
import { KeyRoundIcon, MoreVerticalIcon, RefreshCwIcon, Trash2Icon } from 'lucide-react'
import type { PluginRegistryView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { Frame } from '@/ui/Box'
import { Button, IconButton } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { StatusChip } from '@/ui/kit'
import { EnterToken, RemoveToken } from './RegistryToken'

type Props = { registry: PluginRegistryView; isSyncing: boolean; onSync: () => void }

function Trouble({ registry: { syncError, syncedAt, isListOld } }: { registry: PluginRegistryView }) {
  const t = useT()
  if (syncError === null && !isListOld) return null
  const failed = syncedAt === null ? 'admin.store.registryUnreachable' : 'admin.store.registryTrouble'
  return (
    <Callout tone={syncError === null ? 'warning' : 'danger'} title={t(syncError === null ? 'admin.store.listOld' : failed)} className="mt-3">
      {syncError === null ? null : <p className="break-words">{serverError(t, syncError)}</p>}
      {isListOld ? (
        <p>
          {syncError === null ? null : `${t('admin.store.listOld')} `}
          {t('admin.store.listOldBody')}
        </p>
      ) : null}
    </Callout>
  )
}

export function RegistryRow({ registry, isSyncing, onSync }: Props) {
  const t = useT()
  const format = useFormat()
  const [asked, setAsked] = useState<'enter' | 'remove' | null>(null)
  const { token } = registry
  const entries: MenuEntry[] = [
    { id: 'enter', label: t(token ? 'admin.store.tokenReplace' : 'admin.store.tokenEnter'), icon: KeyRoundIcon, onSelect: () => setAsked('enter') },
    ...(token ? [{ id: 'remove', label: t('admin.store.tokenRemove'), icon: Trash2Icon, danger: true, onSelect: () => setAsked('remove') }] : []),
  ]
  const setOn = token ? format.date(token.setAt) : ''
  return (
    <Frame className="p-3">
      <div className="flex flex-wrap items-center justify-between gap-3 text-sm">
        <div className="min-w-0 flex-1 basis-52">
          <p className="font-medium text-foreground">{registry.name}</p>
          <p className="truncate text-xs text-muted-foreground">{registry.url}</p>
          {registry.listMadeAt === null ? null : <p className="text-xs text-muted-foreground">{t('admin.store.listFrom', { date: format.date(registry.listMadeAt) })}</p>}
          {token ? <p className="text-xs text-muted-foreground">{token.setBy === null ? t('admin.store.tokenSetOn', { date: setOn }) : t('admin.store.tokenSetBy', { date: setOn, name: token.setBy })}</p> : null}
        </div>
        <div className="flex items-center gap-2">
          <StatusChip outlined label={t.plural('admin.store.appCount', registry.pluginCount)} />
          <Button variant="outlined" compact icon={RefreshCwIcon} disabled={isSyncing} onClick={onSync}>
            {t('admin.store.sync')}
          </Button>
          <Menu align="end" trigger={<IconButton small icon={MoreVerticalIcon} label={t('admin.store.registryMore', { name: registry.name })} />} entries={entries} />
        </div>
      </div>
      <Trouble registry={registry} />
      {asked === 'enter' ? <EnterToken registry={registry} onClose={() => setAsked(null)} /> : null}
      {asked === 'remove' ? <RemoveToken registry={registry} onClose={() => setAsked(null)} /> : null}
    </Frame>
  )
}
