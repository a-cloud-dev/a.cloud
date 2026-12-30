import { useRef, useState } from 'react'
import type { SearchKind, SearchSettings } from '@/types/api'
import { useT } from '@/i18n'
import { serverError, shownErrors } from '@/i18n/serverErrors'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Card } from '@/ui/Card'
import { TextField, Switch } from '@/ui/Fields'
import { SettingRow } from '@/ui/SettingRow'
import { RadioList } from '@/ui/RadioList'
import { StatusChip } from '@/ui/kit'
import { useSettingsForm } from '@/ui/hooks/useSettingsForm'
import { ConfirmRemoteDialog } from './ConfirmRemoteDialog'
import { draftOf, isReady, needsConfirmation, requestOf, startingKinds, type Draft } from './model'

export function EmbeddingsCard({ settings }: { settings: SearchSettings }) {
  const t = useT()
  const saved = settings.embeddings
  const [confirming, setConfirming] = useState(false)
  const consent = useRef<{ confirmRemote: boolean; kinds: SearchKind[] | null }>({ confirmRemote: false, kinds: null })
  const form = useSettingsForm<Draft>({
    start: draftOf(saved),
    address: '/admin/search/settings',
    saved: t('admin.search.saved'),
    request: (typed) => requestOf(typed, consent.current.confirmRemote, consent.current.kinds),
    settled: (typed) => {
      setConfirming(false)
      return typed
    },
    refused: () => {
      setConfirming(false)
      return t('admin.search.failed')
    },
  })
  const draft = form.data
  const error = serverError(t, shownErrors(form.errors)[0]?.[1])
  const save = (confirmRemote: boolean, kinds: SearchKind[] | null) => {
    consent.current = { confirmRemote, kinds }
    form.save()
  }
  const submit = () => (needsConfirmation(saved, draft) ? setConfirming(true) : save(false, null))
  const patch = (next: Partial<Draft>) => {
    form.patch(next)
    form.clearErrors()
  }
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
      {saved.remote && saved.endpoint.startsWith('http://') ? <Callout tone="warning" title={t('admin.search.notEncrypted')}>{t('admin.search.notEncryptedBody')}</Callout> : null}
      {saved.remote && saved.confirmedBy !== null ? <StatusChip label={t('admin.search.confirmedBy', { id: saved.confirmedBy })} signal="blue" /> : null}
      {error ? <Callout tone="warning" title={t('admin.search.failed')}>{error}</Callout> : null}
      <div>
        <Button variant="filled" disabled={!form.isDirty || !isReady(draft) || form.processing} onClick={submit}>
          {t('common.save')}
        </Button>
      </div>
      {confirming ? <ConfirmRemoteDialog endpoint={draft.endpoint.trim()} initial={startingKinds(saved)} busy={form.processing} onConfirm={(kinds) => save(true, kinds)} onCancel={() => setConfirming(false)} /> : null}
    </Card>
  )
}
