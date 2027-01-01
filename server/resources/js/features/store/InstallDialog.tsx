import { useState } from 'react'
import type { StoreChoiceView, StoreOfferView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Dialog } from '@/ui/Dialog'
import { Item, List } from '@/ui/List'
import { RadioList } from '@/ui/RadioList'
import { StatusChip } from '@/ui/kit/StatusChip'
import { install, isReady, type Picks } from './install'
import { managedSentence } from './managed'
import { RefusedInstall } from './RefusedInstall'
import { refusalOf, type Refusal } from './refusal'
import { PermissionList } from './PermissionList'
import { StaysOff } from './TurnedOff'

function actionKey(offer: StoreOfferView, isUpdate: boolean) {
  if (isUpdate) return offer.turnsOn ? 'store.updateOn' : 'store.update'
  return offer.turnsOn ? 'store.installOn' : 'store.install'
}

function Choice({ choice, value, onChange }: { choice: StoreChoiceView; value: string; onChange: (provider: string) => void }) {
  const t = useT()
  const candidates = choice.candidates.map((view) => ({ id: view.edge.provider, label: view.name, hint: view.title }))
  const options = choice.required ? candidates : [{ id: '', label: t('store.chooseNone') }, ...candidates]
  return (
    <fieldset className="m-0 border-0 p-0">
      <legend className="mb-1 p-0 text-sm font-semibold">{t('store.choose')}</legend>
      <RadioList label={t('store.choose')} value={value} options={options} onChange={onChange} />
    </fieldset>
  )
}

type Props = { id: string; name: string; offer: StoreOfferView; source: string | null; isUpdate: boolean; onClose: () => void }

export function InstallDialog({ id, name, offer, source, isUpdate, onClose }: Props) {
  const t = useT()
  const format = useFormat()
  const [{ changed, refusal }, setAnswer] = useState<{ changed: boolean; refusal: Refusal | null }>({ changed: false, refusal: null })
  const [picks, setPicks] = useState<Picks>({})
  const users = offer.connections.filter((view) => view.edge.consumer !== id && !view.isTurnedOff)
  return (
    <Dialog
      onClose={onClose}
      title={t(isUpdate ? 'store.updateTitle' : 'store.installTitle', { name })}
      description={offer.blocked === null ? t('store.installLead') : undefined}
      cross="cancel"
      focusFirstField={false}
      actions={
        <>
          <Button variant="outlined" onClick={onClose}>
            {t('common.cancel')}
          </Button>
          <Button variant="filled" disabled={!isReady(offer, picks)} onClick={() => install(id, offer, picks, () => setAnswer({ changed: true, refusal: null }), (errors) => setAnswer((before) => ({ ...before, refusal: refusalOf(errors) })))}>
            {t(actionKey(offer, isUpdate))}
          </Button>
        </>
      }
    >
      {refusal ? <RefusedInstall name={refusal.app === undefined || refusal.app === id ? name : refusal.app} refusal={refusal} /> : null}
      {offer.blocked !== null ? (
        <Callout tone="danger">{managedSentence(t, format, offer.refused ?? {}) ?? t('store.blocked', { reason: offer.blocked })}</Callout>
      ) : (
        <div className="flex max-h-96 min-w-0 flex-col gap-3 overflow-y-auto">
          {changed ? <Callout tone="warning">{t('store.changed')}</Callout> : null}
          {offer.isSendingPersonalData ? <Callout tone="warning">{t('store.sendsPersonalData')}</Callout> : null}
          {offer.isNewlyTakingCopies ? <Callout tone="warning">{t('store.takesCopies')}</Callout> : null}
          <PermissionList entries={offer.permissions} connections={offer.connections.filter((view) => view.edge.consumer === id)} events={offer.subscriptions} />
          <StaysOff app={name} offer={offer} />
          {users.length === 0 ? null : (
            <List label={t('store.connects')}>
              {users.map((view) => (
                <Item key={`${view.edge.consumer} ${view.edge.interface}`} title={view.title} description={view.hint} trailing={view.isNew ? <StatusChip label={t('store.new')} tone="warning" /> : undefined} />
              ))}
            </List>
          )}
          {offer.choices.map((choice) => (
            <Choice key={choice.interface} choice={choice} value={picks[choice.interface] ?? ''} onChange={(provider) => setPicks({ ...picks, [choice.interface]: provider })} />
          ))}
        </div>
      )}
      {source === null ? null : <p className="text-sm text-muted-foreground">{t('store.from', { source })}</p>}
    </Dialog>
  )
}
