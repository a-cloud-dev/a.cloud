import { router } from '@inertiajs/react'
import { useT } from '@/i18n'
import { Card } from '@/ui/Card'
import { TextField } from '@/ui/Fields'

export function Retention({ days }: { days: number }) {
  const t = useT()
  const save = (typed: number) => {
    if (typed !== days) router.put('/admin/audit/settings', { retentionDays: typed }, { preserveScroll: true })
  }
  return (
    <Card title={t('audit.retentionTitle')} description={t('audit.retentionBody')} className="mt-6 max-w-140">
      <TextField label={t('audit.retentionDays')} type="number" defaultValue={days} onBlur={(event) => save(Number(event.target.value))} />
    </Card>
  )
}
