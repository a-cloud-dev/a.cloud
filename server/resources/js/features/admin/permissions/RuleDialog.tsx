import type { FormEvent } from 'react'
import { useForm } from '@inertiajs/react'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Dialog, DialogActions } from '@/ui/Dialog'
import { SelectField, Switch, TextField } from '@/ui/Fields'
import { SegmentedControl } from '@/ui/SegmentedControl'
import { notify } from '@/ui/dom/snackbar'
import type { IamRuleView } from '@/types/api'
import { errorAt, errorsElsewhere } from './fieldErrors'
import { draftOf, newDraft, requestOf, rolesOf, type Data, type Draft } from './model'
import { RuleActions } from './RuleActions'
import { WhereFields, WhoFields } from './RuleFields'
import { appLabel, sentence } from './ruleText'

export function RuleDialog({ data, rule, onClose }: { data: Data; rule: IamRuleView | null; onClose: () => void }) {
  const t = useT()
  const { data: draft, setData, transform, post, put, errors, processing } = useForm<Draft>(rule ? draftOf(rule, data) : newDraft(data.catalogue.apps[0]?.app ?? 'site'))
  const locked = rule?.builtIn === true
  const set = (patch: Partial<Draft>) => setData({ ...draft, ...patch })
  const actions = data.catalogue.actions.filter((action) => action.app === draft.app && (draft.effect === 'deny' || action.grantable))
  const incomplete = draft.name.trim() === '' || (!locked && (draft.actions.length === 0 || draft.who.endsWith(':')))
  const submit = (event: FormEvent) => {
    event.preventDefault()
    transform(requestOf)
    const finish = () => {
      notify(t('admin.permissions.rules.saved'))
      onClose()
    }
    const options = { preserveScroll: true, only: ['rules'], onSuccess: finish }
    if (rule) put(`/admin/iam/rules/${rule.id}`, options)
    else post('/admin/iam/rules', options)
  }
  return (
    <Dialog open onOpenChange={(open) => (open ? undefined : onClose())} title={t(rule ? 'admin.permissions.editor.edit' : 'admin.permissions.editor.new')} description={locked ? t('admin.permissions.editor.builtIn') : undefined} width={640}>
      <form onSubmit={submit} className="grid gap-3">
        {errorsElsewhere(t, errors).map((text) => (
          <Callout key={text} tone="warning">
            {text}
          </Callout>
        ))}
        <TextField label={t('admin.permissions.editor.name')} value={locked && rule ? rule.name : draft.name} onChange={(event) => set({ name: event.target.value })} disabled={locked} required autoFocus maxLength={120} error={errorAt(t, errors, 'name')} />
        <TextField label={t('admin.permissions.editor.description')} value={locked && rule ? rule.description : draft.description} onChange={(event) => set({ description: event.target.value })} disabled={locked} maxLength={1000} error={errorAt(t, errors, 'description')} />
        {locked ? null : (
          <>
            <div className="flex flex-wrap items-end gap-3">
              <div className="grid gap-1">
                <span className="text-xs text-muted-foreground">{t('admin.permissions.editor.effect')}</span>
                <SegmentedControl label={t('admin.permissions.editor.effect')} value={draft.effect} items={[{ id: 'deny', label: t('admin.permissions.deny') }, { id: 'allow', label: t('admin.permissions.allow') }]} onChange={(effect) => set({ effect, actions: [], condition: 'always', role: '' })} />
              </div>
              <div className="min-w-40 flex-1">
                <SelectField label={t('admin.permissions.editor.app')} value={draft.app} onChange={(event) => set({ app: event.target.value, actions: [], scope: 'all', role: '', condition: 'always' })}>
                  {data.catalogue.apps.map((entry) => (
                    <option key={entry.app} value={entry.app}>
                      {appLabel(t, entry.app)}
                    </option>
                  ))}
                </SelectField>
              </div>
            </div>
            <RuleActions actions={actions} value={draft.actions} error={errorAt(t, errors, 'actions')} onChange={(next) => set({ actions: next })} />
            <div className="grid gap-3 sm:grid-cols-2">
              <WhoFields data={data} draft={draft} error={errorAt(t, errors, 'principal')} set={set} />
              <WhereFields data={data} draft={draft} roles={rolesOf(data.catalogue, draft.app)} errors={{ scope: errorAt(t, errors, 'scope'), condition: errorAt(t, errors, 'condition') }} set={set} />
            </div>
            <div className="rounded-md bg-sidebar px-3 py-2 text-sm">
              <span className="mr-2 text-xs font-medium text-muted-foreground">{t('admin.permissions.editor.preview')}</span>
              {sentence(t, data, draft)}
            </div>
          </>
        )}
        <div className="flex items-center gap-2">
          <Switch checked={draft.enabled} label={t('admin.permissions.editor.enabled')} onChange={(enabled) => set({ enabled })} />
          <span className="text-sm">{t('admin.permissions.editor.enabled')}</span>
        </div>
        <DialogActions>
          <Button onClick={onClose}>{t('common.cancel')}</Button>
          <Button type="submit" variant="filled" disabled={processing || incomplete}>
            {t('admin.permissions.editor.save')}
          </Button>
        </DialogActions>
      </form>
    </Dialog>
  )
}
