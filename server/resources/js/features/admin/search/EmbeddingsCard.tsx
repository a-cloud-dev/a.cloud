import { useReducer } from 'react'
import { router } from '@inertiajs/react'
import { httpApi } from '@/http/client'
import type { SearchKind, SearchSettings } from '@/types/api'
import { useT } from '@/i18n'
import { failureText } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { TextField, Switch } from '@/ui/Fields'
import { SettingRow } from '@/ui/SettingRow'
import { RadioList } from '@/ui/RadioList'
import { StatusChip } from '@/ui/kit'
import { notify } from '@/ui/dom/snackbar'
import { ConfirmRemoteDialog } from './ConfirmRemoteDialog'
import { draftOf, isReady, needsConfirmation, requestOf, startingKinds, type Draft } from './model'

type State = { draft: Draft; error: string | null; busy: boolean; confirming: boolean }
type Action = { type: 'draft'; patch: Partial<Draft> } | { type: 'error'; message: string } | { type: 'busy'; on: boolean } | { type: 'confirming'; on: boolean }

function reduce(state: State, action: Action): State {
  if (action.type === 'draft') return { ...state, draft: { ...state.draft, ...action.patch }, error: null }
  if (action.type === 'error') return { ...state, error: action.message, busy: false }
  if (action.type === 'busy') return { ...state, busy: action.on }
  return { ...state, confirming: action.on }
}

export function EmbeddingsCard({ settings }: { settings: SearchSettings }) {
  const t = useT()
  const saved = settings.embeddings
  const [state, dispatch] = useReducer(reduce, saved, (start): State => ({ draft: draftOf(start), error: null, busy: false, confirming: false }))
  const { draft, busy } = state
  const dirty = JSON.stringify(draft) !== JSON.stringify(draftOf(saved))
  async function save(confirmRemote: boolean, kinds: SearchKind[] | null): Promise<void> {
    dispatch({ type: 'busy', on: true })
    try {
      await httpApi.updateSearchSettings(requestOf(draft, confirmRemote, kinds))
      router.reload({ only: ['settings'] })
      notify(t('admin.search.saved'))
    } catch (failure) {
      dispatch({ type: 'confirming', on: false })
      dispatch({ type: 'error', message: failureText(t, failure) })
    }
  }
  const submit = () => (needsConfirmation(saved, draft) ? dispatch({ type: 'confirming', on: true }) : save(false, null))
  const patch = (next: Partial<Draft>) => dispatch({ type: 'draft', patch: next })
  return (
    <Card title={t('admin.search.title')} description={t('admin.search.cardBody')}>
      {settings.vectorsAvailable ? null : <Callout tone="warning" title={t('admin.search.noVectors')}>{t('admin.search.noVectorsBody')}</Callout>}
      <SettingRow title={t('admin.search.enable')} description={t('admin.search.enableBody')}>
        <span className="flex items-center gap-3">
          <StatusChip label={saved.enabled ? t('admin.search.on') : t('admin.search.off')} signal={saved.enabled ? 'green' : 'gray'} />
          <Switch checked={draft.enabled} onChange={(enabled) => patch({ enabled })} label={t('admin.search.enable')} disabled={!settings.vectorsAvailable} />
        </span>
      </SettingRow>
      {draft.enabled ? (
        <SettingRow title={t('admin.search.rerank')} description={t('admin.search.rerankBody')}>
          <Switch checked={draft.rerank} onChange={(rerank) => patch({ rerank })} label={t('admin.search.rerank')} />
        </SettingRow>
      ) : null}
      {draft.enabled ? (
        <div className="grid gap-3 border-t border-border pt-3">
          <p className="text-sm font-medium">{t('admin.search.where')}</p>
          <RadioList
            label={t('admin.search.where')}
            value={draft.remote ? 'remote' : 'local'}
            onChange={(next) => patch({ remote: next === 'remote' })}
            options={[
              { id: 'local', label: t('admin.search.local'), disabled: !settings.embedderAvailable },
              { id: 'remote', label: t('admin.search.remote') },
            ]}
          />
          {settings.embedderAvailable ? null : <Callout title={t('admin.search.noEmbedder')}>{t('admin.search.noEmbedderBody')}</Callout>}
          {draft.remote ? (
            <div className="grid max-w-120 gap-3">
              <p className="text-sm text-muted-foreground">{t('admin.search.remoteBody')}</p>
              <TextField label={t('admin.search.endpoint')} helper={t('admin.search.endpointHint')} value={draft.endpoint} onChange={(event) => patch({ endpoint: event.target.value })} autoComplete="off" />
              <TextField label={t('admin.search.model')} helper={t('admin.search.modelHint')} value={draft.model} onChange={(event) => patch({ model: event.target.value })} autoComplete="off" />
            </div>
          ) : null}
        </div>
      ) : null}
      {saved.remote && saved.confirmedBy !== null ? <StatusChip label={t('admin.search.confirmedBy', { id: saved.confirmedBy })} signal="blue" /> : null}
      {state.error ? <Callout tone="warning" title={t('admin.search.failed')}>{state.error}</Callout> : null}
      <div>
        <Button variant="filled" disabled={!dirty || !isReady(draft) || busy} onClick={submit}>
          {t('common.save')}
        </Button>
      </div>
      {state.confirming ? <ConfirmRemoteDialog endpoint={draft.endpoint.trim()} initial={startingKinds(saved)} busy={busy} onConfirm={(kinds) => save(true, kinds)} onCancel={() => dispatch({ type: 'confirming', on: false })} /> : null}
    </Card>
  )
}
