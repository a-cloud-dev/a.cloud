import { Fragment, useState } from 'react'
import { router } from '@inertiajs/react'
import { useT } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { RowButtons } from '@/ui/ActionCell'
import { Button } from '@/ui/Button'
import { ConfirmRow } from '@/ui/InlineConfirm'
import { Empty } from '@/ui/Empty'
import { Switch } from '@/ui/Fields'
import { StatusChip, Tag } from '@/ui/kit'
import { Card } from '@/ui/Card'
import { Toolbar, HOVER_ACTION, ROW_CLASS } from '@/ui/Toolbar'
import { notify, notifyError } from '@/ui/dom/snackbar'
import { openRow, useListKeys } from '@/ui/hooks/useListKeys'
import { ActionCell, ActionHead, Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/ui/Table'
import { closes } from '@/ui/closes'
import type { IamRuleView } from '@/types/api'
import type { RuleErrors } from './fieldErrors'
import { draftOf, requestOf, type Data } from './model'
import { RuleDialog } from './RuleDialog'
import { actionsText, scopeText, whenText, whoText } from './ruleText'
import { PencilIcon, PlusIcon, Trash2Icon } from 'lucide-react'

type Dialog = { kind: 'edit'; rule: IamRuleView | null } | { kind: 'delete'; rule: IamRuleView } | null

export function RulesPanel({ data, highlight }: { data: Data; highlight: number | null }) {
  const t = useT()
  const [dialog, setDialog] = useState<Dialog>(null)
  useListKeys()
  function toggle(rule: IamRuleView, enabled: boolean): void {
    const refused = (errors: RuleErrors) => notifyError(serverError(t, Object.values(errors)[0]) ?? t('error.generic'))
    router.put(`/admin/iam/rules/${rule.id}`, requestOf({ ...draftOf(rule, data), enabled }), { preserveScroll: true, only: ['rules'], onError: refused })
  }
  function remove(rule: IamRuleView): void {
    setDialog(null)
    router.delete(`/admin/iam/rules/${rule.id}`, { preserveScroll: true, only: ['rules'], onSuccess: () => notify(t('admin.permissions.rules.deleted')) })
  }
  const add = (
    <Button variant="filled" icon={PlusIcon} onClick={() => setDialog({ kind: 'edit', rule: null })}>
      {t('admin.permissions.rules.new')}
    </Button>
  )
  return (
    <>
      <p className="mb-4 text-sm text-muted-foreground">{t('admin.permissions.rules.lead')}</p>
      <Toolbar label={t('admin.permissions.tab.rules')} end={add}>
        <span className="text-sm text-muted-foreground">{t.plural('admin.permissions.rules.count', data.rules.length)}</span>
      </Toolbar>
      {data.rules.length === 0 ? (
        <Empty layout="note" title={t('admin.permissions.rules.empty')} action={add}>
          {t('admin.permissions.rules.emptyBody')}
        </Empty>
      ) : (
        <Card flush>
          <Table aria-label={t('admin.permissions.tab.rules')}>
            <TableHeader>
              <TableRow>
                <TableHead>{t('admin.permissions.col.rule')}</TableHead>
                <TableHead>{t('admin.permissions.col.effect')}</TableHead>
                <TableHead className="hidden lg:table-cell">{t('admin.permissions.col.applies')}</TableHead>
                <TableHead>{t('admin.permissions.col.enabled')}</TableHead>
                <ActionHead />
              </TableRow>
            </TableHeader>
            <TableBody>
              {data.rules.map((rule) => {
                const draft = draftOf(rule, data)
                const when = whenText(t, draft)
                return (
                  <Fragment key={rule.id}>
                  <TableRow data-row tabIndex={-1} data-state={rule.id === highlight ? 'selected' : undefined} className={ROW_CLASS} onClick={(event) => openRow(event, () => setDialog({ kind: 'edit', rule }))}>
                    <TableCell className="max-w-90 py-2 whitespace-normal">
                      <span className="flex items-center gap-2">
                        <span className="text-base">{rule.name}</span>
                        {rule.builtIn ? <Tag>{t('admin.permissions.builtIn')}</Tag> : null}
                      </span>
                      {rule.description ? <span className="block truncate text-sm text-muted-foreground">{rule.description}</span> : null}
                    </TableCell>
                    <TableCell>
                      <StatusChip label={t(rule.effect === 'allow' ? 'admin.permissions.allow' : 'admin.permissions.deny')} signal={rule.effect === 'allow' ? 'green' : 'red'} />
                    </TableCell>
                    <TableCell className="hidden max-w-100 py-2 whitespace-normal text-muted-foreground lg:table-cell">
                      <span className="block truncate text-foreground">{actionsText(t, data, rule.actions)}</span>
                      <span className="block truncate text-sm">{[whoText(t, data, draft.who), scopeText(t, data, draft), when].filter(Boolean).join(' · ')}</span>
                    </TableCell>
                    <TableCell>
                      <Switch checked={rule.enabled} label={t('admin.permissions.rules.enable', { name: rule.name })} onChange={(checked) => toggle(rule, checked)} />
                    </TableCell>
                    <ActionCell className="w-24 text-right">
                      <div className={`flex justify-end ${HOVER_ACTION}`}>
                        <RowButtons
                          label={t('admin.permissions.rules.actions', { name: rule.name })}
                          buttons={[
                            { id: 'edit', icon: PencilIcon, label: t('admin.permissions.rules.edit', { name: rule.name }), onSelect: () => setDialog({ kind: 'edit', rule }) },
                            ...(rule.builtIn ? [] : [{ id: 'delete', icon: Trash2Icon, danger: true, label: t('admin.permissions.rules.delete', { name: rule.name }), onSelect: () => setDialog({ kind: 'delete', rule }) }]),
                          ]}
                        />
                      </div>
                    </ActionCell>
                  </TableRow>
                  {dialog?.kind === 'delete' && dialog.rule.id === rule.id ? (
                    <ConfirmRow
                      columns={5}
                      title={t('admin.permissions.rules.deleteTitle', { name: rule.name })}
                      description={t('admin.permissions.rules.deleteBody')}
                      confirmLabel={t('admin.permissions.rules.delete', { name: rule.name })}
                      cancelLabel={t('common.cancel')}
                      onConfirm={() => remove(rule)}
                      onCancel={() => setDialog(null)}
                    />
                  ) : null}
                  </Fragment>
                )
              })}
            </TableBody>
          </Table>
        </Card>
      )}
      {dialog?.kind === 'edit' ? <RuleDialog key={dialog.rule?.id ?? 'new'} data={data} rule={dialog.rule} onClose={() => setDialog(closes(dialog))} /> : null}
    </>
  )
}
