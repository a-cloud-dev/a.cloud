import { router } from '@inertiajs/react'
import { DefaultApps } from './DefaultApps'
import { DefaultBegins } from './DefaultBegins'
import type { GivenFileView, GivenReadingView } from '@/types/api'
import { kindWords } from '@/i18n/readingKinds'
import { useInstalledApps } from '@/apps/installed'
import { useFormat, useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Item, List } from '@/ui/List'
import { notify } from '@/ui/dom/snackbar'
import { AccountPage } from './AccountPage'
import { FileIcon, FilesIcon, FolderIcon, Trash2Icon } from 'lucide-react'

export function AppFilesView({ given, reading }: { given: GivenFileView[]; reading: GivenReadingView[] }) {
  const t = useT()
  const format = useFormat()
  const installed = useInstalledApps()
  const appName = (id: string) => installed.find((app) => app.id === id)?.name ?? id
  const nameOf = (one: GivenFileView) => one.name ?? t('account.appFiles.hidden')
  const takeBack = (one: GivenFileView) =>
    router.delete(`/account/app-files/${one.plugin}/${one.node}`, { preserveScroll: true, only: ['given'], onSuccess: () => notify(t('account.appFiles.takenBack')) })
  const stopReading = (one: GivenReadingView) =>
    router.delete(`/account/app-files/${one.plugin}/reading`, { preserveScroll: true, only: ['reading'], onSuccess: () => notify(t('account.appFiles.takenBack')) })
  return (
    <AccountPage title={t('account.appFiles.title')} tab={t('account.nav.appFiles')} lead={t('account.appFiles.lead')}>
      <Card title={t('account.nav.appFiles')}>
        {given.length === 0 ? (
          <p className="text-sm text-muted-foreground">{t('account.appFiles.empty')}</p>
        ) : (
          <List plain label={t('account.nav.appFiles')}>
            {given.map((one) => (
              <Item
                key={`${one.plugin}-${one.node}`}
                icon={one.isDir ? FolderIcon : FileIcon}
                title={nameOf(one)}
                description={`${appName(one.plugin)} · ${t(one.write ? 'account.appFiles.write' : 'account.appFiles.read')} · ${format.date(one.givenAt)}`}
                actions={<IconButton icon={Trash2Icon} label={t('account.appFiles.takeBack', { name: nameOf(one) })} onClick={() => takeBack(one)} />}
              />
            ))}
          </List>
        )}
      </Card>
      {reading.length === 0 ? null : (
        <Card title={t('account.appFiles.reading')} description={t('account.appFiles.readingBody')}>
          <List plain label={t('account.appFiles.reading')}>
            {reading.map((one) => (
              <Item
                key={one.plugin}
                icon={FilesIcon}
                title={appName(one.plugin)}
                description={`${kindWords(t, one.kinds)} · ${t(one.withShared ? 'account.appFiles.withShared' : 'account.appFiles.own')} · ${format.date(one.givenAt)}`}
                actions={<IconButton icon={Trash2Icon} label={t('account.appFiles.takeBack', { name: appName(one.plugin) })} onClick={() => stopReading(one)} />}
              />
            ))}
          </List>
        </Card>
      )}
      <DefaultApps />
      <DefaultBegins />
    </AccountPage>
  )
}
