import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'

type Props = { id: string; name: string; needs: readonly string[] }

export function AppNeeds({ id, name, needs }: Props) {
  const t = useT()
  if (needs.length === 0) return null
  return (
    <Callout tone="warning" title={t('store.settings.needs', { name, settings: needs.join(', ') })}>
      <Button variant="outlined" compact href={`/admin/apps/${encodeURIComponent(id)}?tab=settings`} aria-label={`${t('store.settings.enter')}: ${name}`}>
        {t('store.settings.enter')}
      </Button>
    </Callout>
  )
}
