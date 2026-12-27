import type { UnopenedFile } from '@/types/api'
import { useAppLookup } from '@/apps/installed'
import { useT } from '@/i18n'
import { SettledButton } from '@/ui/SettledButton'
import { Empty } from '@/ui/Empty'
import { Page } from '@/ui/Page'
import { openAsked } from '@/features/opening/light'

export function Unopened({ file }: { file: UnopenedFile }) {
  const t = useT()
  const app = useAppLookup()(file.app).name
  const title = t('files.unopened.title', { name: file.name, app })
  return (
    <Page tab={title}>
      <Empty
        title={title}
        body={t('files.unopened.body', { app })}
        action={
          <SettledButton onClick={() => openAsked(file)}>
            {t('files.action.open')}
          </SettledButton>
        }
      />
    </Page>
  )
}
