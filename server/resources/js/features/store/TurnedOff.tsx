import { router } from '@inertiajs/react'
import type { StoreOfferView, StoreTurnedOff } from '@/types/api'
import { useT } from '@/i18n'
import type { MessageKey } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Item, List } from '@/ui/List'

const SENTENCES: Readonly<Record<StoreTurnedOff['refusal']['kind'], MessageKey>> = {
  permission: 'store.off.permission',
  connection: 'store.off.connection',
  event: 'store.off.event',
}

export function TurnedOff({ id, app, entries, readOnly = false }: { id: string; app: string; entries: readonly StoreTurnedOff[]; readOnly?: boolean }) {
  const t = useT()
  if (entries.length === 0) return null
  return (
    <List label={t('store.turnedOff')}>
      {entries.map(({ refusal, name }) => {
        const sentence = t(SENTENCES[refusal.kind], { name, app })
        return (
          <Item
            key={`${refusal.kind} ${refusal.subject} ${refusal.object}`}
            title={sentence}
            trailing={readOnly ? undefined : (
              <Button variant="outlined" aria-label={`${t('store.allow')}: ${name}`} onClick={() => router.post(`/admin/apps/${encodeURIComponent(id)}/allow`, { ...refusal }, { preserveScroll: true })}>
                {t('store.allow')}
              </Button>
            )}
          />
        )
      })}
    </List>
  )
}

export function StaysOff({ app, offer }: { app: string; offer: StoreOfferView }) {
  const t = useT()
  const names = [...offer.permissions.filter((view) => view.isTurnedOff).map((view) => view.title), ...offer.subscriptions.filter((view) => view.isTurnedOff).map((view) => view.title), ...offer.connections.filter((view) => view.isTurnedOff).map((view) => t('store.connectionTo', { name: view.name }))]
  if (names.length === 0) return null
  return (
    <Callout tone="warning" title={t('store.staysOff')}>
      <ul aria-label={t('store.staysOff')} className="m-0 list-disc pl-5">
        {names.map((name) => (
          <li key={name}>{name}</li>
        ))}
      </ul>
      <p className="m-0">{t('store.staysOffHint', { app })}</p>
    </Callout>
  )
}
