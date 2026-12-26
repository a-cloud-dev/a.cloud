import { useState } from 'react'
import { useT } from '@/i18n'
import { SelectField, Switch, TextField } from '@/ui/Fields'
import { FormDialog } from '@/ui/FormDialog'
import { SegmentedControl } from '@/ui/SegmentedControl'
import type { IamRuleView } from '@/types/api'
import { ruleErrors } from './fieldErrors'
import { draftOf, newDraft, requestOf, rolesOf, type Data, type Draft } from './model'
import { RuleActions } from './RuleActions'
import { WhereFields, WhoFields } from './RuleFields'
import { appLabel, sentence } from './ruleText'

export function RuleDialog({ data, rule, onClose }: { data: Data; rule: IamRuleView | null; onClose: () => void }) {
  const t = useT()
  const [typed, setTyped] = useState<Partial<Draft>>({})
  const draft: Draft = { ...(rule ? draftOf(rule, data) : newDraft(data.catalogue.apps[0]?.app ?? 'site')), ...typed }
  const locked = rule?.builtIn === true
  const set = (patch: Partial<Draft>) => setTyped({ ...typed, ...patch })
  const actions = data.catalogue.actions.filter((action) => action.app === draft.app && (draft.effect === 'deny' || action.grantable))
  const incomplete = draft.name.trim() === '' || (!locked && (draft.actions.length === 0 || draft.who.endsWith(':')))
  return (
    <FormDialog
      title={t(rule ? 'admin.permissions.editor.edit' : 'admin.permissions.editor.new')}
      description={locked ? t('admin.permissions.editor.builtIn') : undefined}
      submit={t('admin.permissions.editor.save')}
      ready={!incomplete}
      done={t('admin.permissions.rules.saved')}
      action={rule ? `/admin/iam/rules/${rule.id}` : '/admin/iam/rules'}
      method={rule ? 'put' : 'post'}
      transform={() => requestOf(draft)}
      only={['rules']}
      width={640}
      onClose={onClose}
    >
      {(error) => {
        const faults = ruleErrors(t, error)
        return (
          <>
            <TextField label={t('admin.permissions.editor.name')} value={locked && rule ? rule.name : draft.name} onChange={(event) => set({ name: event.target.value })} disabled={locked} required autoFocus maxLength={120} error={faults.name} />
            <TextField label={t('admin.permissions.editor.description')} value={locked && rule ? rule.description : draft.description} onChange={(event) => set({ description: event.target.value })} disabled={locked} maxLength={1000} error={faults.description} />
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
                <RuleActions actions={actions} value={draft.actions} error={faults.actions} onChange={(next) => set({ actions: next })} />
                <div className="grid gap-3 sm:grid-cols-2">
                  <WhoFields data={data} draft={draft} error={faults.principal} set={set} />
                  <WhereFields data={data} draft={draft} roles={rolesOf(data.catalogue, draft.app)} errors={{ scope: faults.scope, condition: faults.condition }} set={set} />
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
          </>
        )
      }}
    </FormDialog>
  )
}
