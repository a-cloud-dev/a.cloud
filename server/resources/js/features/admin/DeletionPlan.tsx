import type { DeletionPlanView } from '@/types/api'
import { httpApi } from '@/http/client'
import { useFormat, useT } from '@/i18n'
import { Callout } from '@/ui/Callout'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'

type Loaded = { plan: DeletionPlanView } | { failed: true } | null

export function DeletionPlan({ id }: { id: number }) {
  const t = useT()
  const format = useFormat()
  const load = (): Promise<Loaded> =>
    httpApi.deletionPlan(id).then(
      (plan) => ({ plan }),
      () => ({ failed: true }),
    )
  const loaded = useAsyncResult<Loaded>(String(id), load, null, 0)
  if (loaded === null) return <p className="text-sm text-muted-foreground">{t('common.loading')}</p>
  if ('failed' in loaded) return <Callout tone="danger">{t('error.generic')}</Callout>
  const { plan } = loaded
  return (
    <div className="grid gap-3">
      <ul aria-label={t('admin.users.plan.title')} className="grid list-disc gap-1 pl-5 text-sm">
        <li>{t('admin.users.plan.files', { files: plan.files, folders: plan.folders, size: format.bytes(plan.bytes) })}</li>
        <li>{t('admin.users.plan.hidden', { trash: format.bytes(plan.trashedBytes), versions: format.bytes(plan.versionBytes) })}</li>
        <li>{t('admin.users.plan.sharing', { links: plan.links, shared: plan.sharedWithOthers })}</li>
        <li>{t('admin.users.plan.tokens', { n: plan.appTokens })}</li>
      </ul>
      <Callout>{t('admin.users.plan.keep', { days: plan.retentionDays })}</Callout>
    </div>
  )
}
