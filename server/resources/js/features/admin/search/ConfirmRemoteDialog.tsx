import { useReducer } from 'react'
import type { SearchKind } from '@/types/api'
import { useT, type MessageKey } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Dialog, DialogActions } from '@/ui/Dialog'
import { Checkbox } from '@/ui/Fields'
import { SAFE_KINDS, SENSITIVE_KINDS, toggled } from './model'

type State = { kinds: SearchKind[]; sensitive: boolean; understood: boolean }
type Action = { type: 'kind'; kind: SearchKind } | { type: 'sensitive'; on: boolean } | { type: 'understood'; on: boolean }

function reduce(state: State, action: Action): State {
  if (action.type === 'kind') return { ...state, kinds: toggled(state.kinds, action.kind) }
  if (action.type === 'understood') return { ...state, understood: action.on }
  const kept = action.on ? state.kinds : state.kinds.filter((kind) => !SENSITIVE_KINDS.includes(kind))
  return { ...state, sensitive: action.on, kinds: kept }
}

type Props = { endpoint: string; initial: SearchKind[]; busy: boolean; onConfirm: (kinds: SearchKind[]) => void; onCancel: () => void }

export function ConfirmRemoteDialog({ endpoint, initial, busy, onConfirm, onCancel }: Props) {
  const t = useT()
  return (
    <Dialog onClose={onCancel} title={t('admin.search.confirm.title')} description={t('admin.search.confirm.body', { endpoint })} width={520}>
      <RemoteConfirmation endpoint={endpoint} initial={initial} busy={busy} onConfirm={onConfirm} onCancel={onCancel} />
    </Dialog>
  )
}

export function RemoteConfirmation({ endpoint, initial, busy, onConfirm, onCancel }: Props) {
  const t = useT()
  const [state, dispatch] = useReducer(reduce, initial, (kinds): State => ({ kinds, sensitive: kinds.some((kind) => SENSITIVE_KINDS.includes(kind)), understood: false }))
  const label = (kind: SearchKind) => t(`admin.search.kind.${kind}` satisfies MessageKey)
  const ready = state.understood && state.kinds.length > 0 && !busy
  return (
    <div className="grid gap-3">
      <Callout tone="warning" title={t('admin.search.confirm.leaves')}>
        {t('admin.search.confirm.leavesBody', { endpoint })}
      </Callout>
      <fieldset className="grid gap-0.5">
        <legend className="text-sm font-medium">{t('admin.search.confirm.kinds')}</legend>
        {SAFE_KINDS.map((kind) => (
          <Checkbox key={kind} label={label(kind)} checked={state.kinds.includes(kind)} onChange={() => dispatch({ type: 'kind', kind })} />
        ))}
      </fieldset>
      <Checkbox label={t('admin.search.confirm.sensitive')} checked={state.sensitive} onChange={(event) => dispatch({ type: 'sensitive', on: event.target.checked })} />
      {state.sensitive ? (
        <fieldset className="grid gap-0.5 pl-6">
          <legend className="sr-only">{t('admin.search.confirm.sensitiveKinds')}</legend>
          {SENSITIVE_KINDS.map((kind) => (
            <Checkbox key={kind} label={label(kind)} checked={state.kinds.includes(kind)} onChange={() => dispatch({ type: 'kind', kind })} />
          ))}
          <p className="text-sm text-muted-foreground">{t('admin.search.confirm.sensitiveWarning')}</p>
        </fieldset>
      ) : null}
      <p className="text-sm text-muted-foreground">{t('admin.search.confirm.recorded')}</p>
      <Checkbox label={t('admin.search.confirm.understood', { endpoint })} checked={state.understood} onChange={(event) => dispatch({ type: 'understood', on: event.target.checked })} />
      <DialogActions>
        <Button onClick={onCancel}>{t('common.cancel')}</Button>
        <Button variant="filled" disabled={!ready} onClick={() => onConfirm(state.kinds)}>
          {t('admin.search.confirm.send')}
        </Button>
      </DialogActions>
    </div>
  )
}
