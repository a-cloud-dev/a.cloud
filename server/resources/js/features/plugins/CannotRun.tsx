import { usePage } from '@inertiajs/react'
import { useAppLookup } from '@/apps/installed'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Empty } from '@/ui/Empty'
import { Page } from '@/ui/Page'

export function CannotRun({ plugin, why }: { plugin: string; why: 'outdated' | 'refused' }) {
  const t = useT()
  const isAdmin = usePage().props.me?.isAdmin === true
  const name = useAppLookup()(plugin).name
  return (
    <Page tab={name}>
      <Empty
        role="status"
        title={t(`plugin.${why}.title`, { name })}
        body={t(isAdmin ? `plugin.${why}.body` : `plugin.${why}.ask`)}
        action={
          isAdmin ? (
            <Button variant="filled" href={`/admin/apps/${encodeURIComponent(plugin)}`}>
              {t('plugin.outdated.open')}
            </Button>
          ) : null
        }
      />
    </Page>
  )
}
