import { Head, usePage } from '@inertiajs/react'
import { useInstalledApps } from '@/apps/installed'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Empty } from '@/ui/Empty'
import { Page } from '@/ui/Page'

export function NeedsUpdate({ plugin }: { plugin: string }) {
  const t = useT()
  const isAdmin = usePage().props.me?.isAdmin === true
  const name = useInstalledApps().find((app) => app.id === plugin)?.name ?? t('plugin.preparing.unnamed')
  return (
    <Page>
      <Head title={name} />
      <Empty
        role="status"
        title={t('plugin.outdated.title', { name })}
        body={t(isAdmin ? 'plugin.outdated.body' : 'plugin.outdated.ask')}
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
