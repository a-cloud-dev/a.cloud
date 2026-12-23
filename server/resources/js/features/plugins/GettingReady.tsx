import { Head, usePoll } from '@inertiajs/react'
import { useT } from '@/i18n'
import { Empty } from '@/ui/Empty'
import { Page } from '@/ui/Page'
import { ProgressBar } from '@/ui/ProgressBar'

const LOOK_AGAIN_MS = 1500

export function GettingReady({ name }: { name: string }) {
  const t = useT()
  usePoll(LOOK_AGAIN_MS)
  return (
    <Page>
      <Head title={name} />
      <Empty role="status" title={t('plugin.preparing.title')} body={t('plugin.preparing.body', { name })} />
      <div className="mx-auto w-full max-w-60">
        <ProgressBar label={t('plugin.preparing.title')} />
      </div>
    </Page>
  )
}
