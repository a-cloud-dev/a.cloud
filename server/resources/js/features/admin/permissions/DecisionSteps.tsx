import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { StatusChip, Tag } from '@/ui/kit'
import type { IamDecisionView } from '@/types/api'
import type { Data } from './model'

type Props = { decision: IamDecisionView; data: Data; onRule?: (id: number) => void }

export function VerdictChip({ decision }: { decision: IamDecisionView }) {
  const t = useT()
  if (decision.allowed) return <StatusChip label={t('admin.permissions.result.allowed')} signal="green" />
  return <StatusChip label={t(decision.hidden ? 'admin.permissions.result.hidden' : 'admin.permissions.result.denied')} signal="red" />
}

export function DecisionSteps({ decision, data, onRule }: Props) {
  const t = useT()
  return (
    <ol aria-label={t('admin.permissions.result.steps')} className="m-0 grid list-none gap-2 p-0">
      {decision.steps.map((step, index) => {
        const rule = step.ruleId === null ? null : data.rules.find((candidate) => candidate.id === step.ruleId)
        return (
          <li key={index} className="flex items-center gap-3 text-sm">
            <span className="grid size-5 shrink-0 place-items-center rounded-sm bg-muted text-xs font-medium">{index + 1}</span>
            <span className="min-w-0 flex-1">
              <span className="mr-2 inline-flex gap-1">
                <Tag>{t(step.source === 'rule' ? 'admin.permissions.source.rule' : step.source === 'role' ? 'admin.permissions.source.role' : 'admin.permissions.source.grant')}</Tag>
                {step.verdict === 'info' ? null : <Tag signal={step.verdict === 'allow' ? 'green' : 'red'}>{t(step.verdict === 'allow' ? 'admin.permissions.allow' : 'admin.permissions.deny')}</Tag>}
              </span>
              {step.detail}
              {rule && onRule ? (
                <Button variant="quiet" compact onClick={() => onRule(rule.id)}>
                  {t('admin.permissions.result.rule', { name: rule.name })}
                </Button>
              ) : null}
            </span>
          </li>
        )
      })}
    </ol>
  )
}
