import { router } from '@inertiajs/react'
import { useState } from 'react'
import type { AdminKeyView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { CopyField } from '@/ui/CopyField'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { Section } from '@/ui/Section'

function OwnKey({ id, made }: { id: string; made: AdminKeyView }) {
  const t = useT()
  const format = useFormat()
  const [asking, setAsking] = useState(false)
  const remove = () => router.delete(`/admin/plugins/${encodeURIComponent(id)}/component-keys`, { data: { tenant: made.tenant, name: made.name }, preserveScroll: true, onFinish: () => setAsking(false) })
  return (
    <Section framed title={made.label}>
      <p className="text-sm text-muted-foreground">{t('store.ownKeys.made', { date: format.dateTime(made.createdAt) })}</p>
      <CopyField label={t('store.ownKeys.public')} value={made.public} copyLabel={t('store.ownKeys.copy')} copiedLabel={t('store.ownKeys.copied')} failedLabel={t('store.ownKeys.copyFailed')} />
      {asking ? (
        <InlineConfirm title={t('store.ownKeys.deleteTitle', { name: made.label })} description={t('store.ownKeys.deleteHint')} confirmLabel={t('store.ownKeys.delete')} cancelLabel={t('store.keys.cancel')} onConfirm={remove} onCancel={() => setAsking(false)} />
      ) : (
        <div>
          <Button variant="text" aria-label={`${t('store.ownKeys.delete')}: ${made.label}`} onClick={() => setAsking(true)}>
            {t('store.ownKeys.delete')}
          </Button>
        </div>
      )}
    </Section>
  )
}

export function OwnKeys({ id, keys }: { id: string; keys: readonly AdminKeyView[] }) {
  const t = useT()
  return (
    <div className="grid gap-4">
      <p className="text-sm text-muted-foreground">{t('store.ownKeys.intro')}</p>
      {keys.map((made) => (
        <OwnKey key={`${made.tenant}/${made.name}`} id={id} made={made} />
      ))}
    </div>
  )
}
