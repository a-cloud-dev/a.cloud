import type { StoreAppView } from '@/types/api'
import { useT } from '@/i18n'
import { Section } from '@/ui/Section'
import { PermissionList } from './PermissionList'

export function Allows({ app }: { app: StoreAppView }) {
  const t = useT()
  if (app.card.mustChooseSource && app.source === null) return null
  return (
    <Section title={t('store.allows')} className="lg:col-span-2">
      <PermissionList entries={app.permissions} />
    </Section>
  )
}
