import { type ReactNode, useState } from 'react'
import { ArrowLeftIcon, DownloadIcon, ExternalLinkIcon, RefreshCwIcon } from 'lucide-react'
import type { PluginCatalogItemView } from '@/types/api'
import { useLocale, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { PanelTabs, TabPanel } from '@/ui/PanelTabs'
import { StatusChip } from '@/ui/kit'
import { PluginBrand } from './PluginBrand'
import { PluginMedia } from './PluginMedia'
import { PluginReadme } from './PluginReadme'
import { categoryLabel, pluginDescription, releaseNotes } from './pluginShowcase'

type Props = {
  item: PluginCatalogItemView
  backHref: string
  busy: boolean
  canInstall: boolean
  onInstall: (item: PluginCatalogItemView) => void
}

export function PluginDetails({ item, backHref, busy, canInstall, onInstall }: Props) {
  const t = useT()
  const locale = useLocale()
  const [tab, setTab] = useState('overview')
  const history = item.changelog ?? []
  const readme = Boolean(item.readmeUrl)
  const kind = categoryLabel(item.category)
  const tabs = [
    { id: 'overview', label: t('admin.store.details.overview') },
    ...(history.length > 0 ? [{ id: 'releases', label: t('admin.store.details.changelog') }] : []),
    ...(readme ? [{ id: 'readme', label: t('admin.store.preview.readme') }] : []),
  ]
  const visibleTab = tabs.some((entry) => entry.id === tab) ? tab : 'overview'
  return (
    <article className="grid gap-5">
      <div>
        <Button href={backHref} variant="text" compact icon={ArrowLeftIcon}>{t('admin.store.details.back')}</Button>
      </div>
      <header className="flex flex-wrap items-center justify-between gap-4 border-b border-border pb-4">
        <div className="flex min-w-0 items-center gap-4">
          <PluginBrand item={item} large />
          <div className="min-w-0">
            <h2 className="break-words text-xl font-semibold">{item.name}</h2>
            <p className="text-sm text-muted-foreground">{t('admin.store.byPublisher', { author: item.author || 'a.cloud' })}</p>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {item.installed ? <StatusChip tone={item.enabled ? 'success' : 'neutral'} label={item.enabled ? t('admin.store.installedBadge') : t('admin.store.disabled')} /> : null}
          {item.enabled && item.homeUrl ? <Button href={item.homeUrl} variant="tonal" icon={ExternalLinkIcon}>{t('admin.store.openApp')}</Button> : null}
          {canInstall ? (
            <Button variant="filled" icon={item.hasUpdate ? RefreshCwIcon : DownloadIcon} disabled={busy} onClick={() => onInstall(item)}>
              {item.hasUpdate ? t('admin.store.update') : t('admin.store.install')}
            </Button>
          ) : null}
        </div>
      </header>
      <div className="grid gap-4 xl:grid-cols-4">
        <div className="min-w-0 xl:col-span-3">
          <PanelTabs value={visibleTab} onChange={setTab} tabs={tabs} label={t('admin.store.details')} compact>
            <TabPanel value="overview" className="gap-5 pt-4">
              <PluginMedia item={item} />
              <section className="grid gap-2">
                <h3 className="text-base font-semibold">{t('admin.store.details.about')}</h3>
                <p className="whitespace-pre-line text-sm text-muted-foreground">{pluginDescription(item, locale)}</p>
              </section>
            </TabPanel>
            {history.length > 0 ? (
              <TabPanel value="releases" className="pt-4">
                <ol className="grid gap-3">
                  {history.map((release) => (
                    <li key={release.version}>
                      <Card title={`v${release.version}`} actions={release.date ? <time dateTime={release.date} className="text-xs text-muted-foreground">{release.date}</time> : undefined}>
                        <ul className="grid list-disc gap-1 pl-5 text-sm text-muted-foreground">
                          {releaseNotes(release.entries, locale).map((entry, index) => <li key={`${index}:${entry}`}>{entry}</li>)}
                        </ul>
                      </Card>
                    </li>
                  ))}
                </ol>
              </TabPanel>
            ) : null}
            {readme ? <TabPanel value="readme" className="pt-4"><PluginReadme key={item.readmeUrl} item={item} /></TabPanel> : null}
          </PanelTabs>
        </div>
        <aside className="min-w-0">
          <Card title={t('admin.store.details.info')}>
            <dl className="grid gap-3 text-sm">
              <DetailFact label={t('admin.store.details.version')}>{item.version}</DetailFact>
              {item.category ? <DetailFact label={t('admin.store.details.category')}>{kind ? t(kind) : item.category}</DetailFact> : null}
              <DetailFact label={t('admin.store.details.type')}>{item.builtin ? t('admin.store.suitePlugin') : item.runtime}</DetailFact>
              <DetailFact label={t('admin.network.minZone')}>{item.minZone}</DetailFact>
            </dl>
          </Card>
        </aside>
      </div>
    </article>
  )
}

function DetailFact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="grid gap-0.5">
      <dt className="text-xs text-muted-foreground">{label}</dt>
      <dd className="m-0 break-words font-medium">{children}</dd>
    </div>
  )
}
