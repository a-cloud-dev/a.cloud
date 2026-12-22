import { useReducer, type FormEvent } from 'react'
import { router } from '@inertiajs/react'
import { httpApi } from '@/http/client'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Dialog, DialogActions } from '@/ui/Dialog'
import { SelectField, Switch, TextField } from '@/ui/Fields'
import { SegmentedControl } from '@/ui/SegmentedControl'
import { notify } from '@/ui/hooks/snackbar'
import type { IamRuleView } from '@/types/api'
import { errorFor, problemOf, type Problem } from './fieldErrors'
import { draftOf, newDraft, requestOf, rolesOf, type Data, type Draft } from './model'
import { RuleActions } from './RuleActions'
import { WhereFields, WhoFields } from './RuleFields'
import { appLabel, sentence } from './ruleText'

type State = { draft: Draft; problem: Problem | null; busy: boolean }
type Move = { kind: 'patch'; patch: Partial<Draft> } | { kind: 'busy' } | { kind: 'fail'; problem: Problem }

function reduce(state: State, move: Move): State {
  if (move.kind === 'patch') return { ...state, draft: { ...state.draft, ...move.patch } }
  if (move.kind === 'busy') return { ...state, busy: true, problem: null }
  return { ...state, busy: false, problem: move.problem }
}

export function RuleDialog({ data, rule, onClose }: { data: Data; rule: IamRuleView | null; onClose: () => void }) {
  const t = useT()
  const [{ draft, problem, busy }, dispatch] = useReducer(reduce, rule, (start): State => ({ draft: start ? draftOf(start, data) : newDraft(data.catalogue.apps[0]?.app ?? 'site'), problem: null, busy: false }))
  const locked = rule?.builtIn === true
  const set = (patch: Partial<Draft>) => dispatch({ kind: 'patch', patch })
  const actions = data.catalogue.actions.filter((action) => action.app === draft.app && (draft.effect === 'deny' || action.grantable))
  const incomplete = draft.name.trim() === '' || (!locked && (draft.actions.length === 0 || draft.who.endsWith(':')))
  async function submit(event: FormEvent): Promise<void> {
    event.preventDefault()
    dispatch({ kind: 'busy' })
    try {
      const body = requestOf(draft)
      await (rule ? httpApi.updateIamRule(rule.id, body) : httpApi.createIamRule(body))
      router.reload({ only: ['rules'] })
      notify(t('admin.permissions.rules.saved'))
      onClose()
    } catch (failure) {
      dispatch({ kind: 'fail', problem: problemOf(t, failure) })
    }
  }
  return (
    <Dialog open onOpenChange={(open) => (open ? undefined : onClose())} title={t(rule ? 'admin.permissions.editor.edit' : 'admin.permissions.editor.new')} description={locked ? t('admin.permissions.editor.builtIn') : undefined} width={640}>
      <form onSubmit={submit} className="grid gap-3">
        {problem && problem.field === null ? <Callout tone="warning">{problem.text}</Callout> : null}
        <TextField label={t('admin.permissions.editor.name')} value={locked && rule ? rule.name : draft.name} onChange={(event) => set({ name: event.target.value })} disabled={locked} required autoFocus maxLength={120} error={errorFor(problem, 'name')} />
        <TextField label={t('admin.permissions.editor.description')} value={locked && rule ? rule.description : draft.description} onChange={(event) => set({ description: event.target.value })} disabled={locked} maxLength={1000} error={errorFor(problem, 'description')} />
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
            <RuleActions actions={actions} value={draft.actions} error={errorFor(problem, 'actions')} onChange={(next) => set({ actions: next })} />
            <div className="grid gap-3 sm:grid-cols-2">
              <WhoFields data={data} draft={draft} error={errorFor(problem, 'principal')} set={set} />
              <WhereFields data={data} draft={draft} roles={rolesOf(data.catalogue, draft.app)} errors={{ scope: errorFor(problem, 'scope'), condition: errorFor(problem, 'condition') }} set={set} />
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
          <Button type="submit" variant="filled" disabled={busy || incomplete}>
            {t('admin.permissions.editor.save')}
          </Button>
        </DialogActions>
      </form>
    </Dialog>
  )
}
