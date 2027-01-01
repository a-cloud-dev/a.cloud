import { router, usePage } from '@inertiajs/react'
import { useState, type ReactNode } from 'react'
import type { AdminAppView, InstallationView } from '@/types/api'
import { AppKeys, AppMark, AppNeeds, appHref, AppServers, AuthorQuestion, AppSettings, OwnKeys, AppVersions, CardAction, Installations, isPreparing, ManagedApp, ManagedPermissions, ManagedSettings, mayKeepOnDevices, OnSwitch, Origin, PermissionList, problemOf, ReadingSwitch, RemoveAppDialog, toldBeside, TurnedOff, Withdrawn } from '@/features/store/light'
import { useT } from '@/i18n'
import type { MessageKey } from '@/i18n'
import { PageTitle } from '@/ui/PageHead'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Crumbs } from '@/ui/Crumbs'
import { Switch } from '@/ui/Fields'
import { SettingRow } from '@/ui/SettingRow'
import { Card } from '@/ui/Card'
import { Page } from '@/ui/Page'
import { StatusChip } from '@/ui/kit/StatusChip'
import { TabLinks } from '@/ui/kit/TabLinks'

const used = (app: AdminAppView) => app.versions.find((version) => version.isCurrent)?.connections.filter((view) => view.edge.consumer === app.card.id)

const isManaged = (app: AdminAppView) => app.management.managed !== null

type Tab = { id: string; label: MessageKey; shown: boolean; body: () => ReactNode }

function DefaultFor({ app }: { app: AdminAppView }) {
  const t = useT()
  const set = (extension: string, isDefault: boolean) => router.put(`/admin/apps/${encodeURIComponent(app.card.id)}/opens`, { extension, isDefault }, { preserveScroll: true })
  return (
    <Card title={t('store.opens')}>
      {app.opens.map((one) => {
        const title = t('store.opens.default', { extension: one.extension })
        return (
          <SettingRow key={one.extension} title={title}>
            <Switch label={title} checked={one.isDefault} onChange={(isDefault) => set(one.extension, isDefault)} />
          </SettingRow>
        )
      })}
    </Card>
  )
}

function DefaultBegins({ app }: { app: AdminAppView }) {
  const t = useT()
  const set = (what: string, isDefault: boolean) => router.put(`/admin/apps/${encodeURIComponent(app.card.id)}/begins`, { what, isDefault }, { preserveScroll: true })
  return (
    <Card title={t('store.begins')}>
      {app.begins.map(({ what, name, isDefault }) => (
        <SettingRow key={what} title={name}>
          <Switch label={t('store.begins.default', { action: name })} checked={isDefault} onChange={(next) => set(what, next)} />
        </SettingRow>
      ))}
    </Card>
  )
}

function KeysTab({ app }: { app: AdminAppView }) {
  return (
    <div className="grid gap-4">
      {app.secrets.length > 0 ? <AppKeys id={app.card.id} secrets={app.secrets} hosts={app.secretHosts} readOnly={isManaged(app)} /> : null}
      {app.keys.length > 0 ? <OwnKeys id={app.card.id} keys={app.keys} readOnly={isManaged(app)} /> : null}
    </div>
  )
}

function Permissions({ app }: { app: AdminAppView }) {
  return (
    <>
      {app.reading ? <ReadingSwitch id={app.card.id} app={app.card.name} reading={app.reading} readOnly={isManaged(app)} /> : null}
      {isManaged(app) ? <ManagedPermissions id={app.card.id} app={app.card.name} entries={app.permissions} connections={used(app)} events={app.subscriptions} /> : <PermissionList entries={app.permissions} connections={used(app)} events={app.subscriptions} />}
    </>
  )
}

function tabsOf(app: AdminAppView): Tab[] {
  const all: Tab[] = [
    { id: 'permissions', label: 'store.permissions', shown: true, body: () => <Permissions app={app} /> },
    { id: 'settings', label: 'store.settings', shown: app.settings.length > 0, body: () => (isManaged(app) ? <ManagedSettings settings={app.settings} /> : <AppSettings key={app.card.id} id={app.card.id} settings={app.settings} />) },
    { id: 'servers', label: 'store.servers', shown: app.servers.length > 0, body: () => <AppServers id={app.card.id} needs={app.servers} readOnly={isManaged(app)} /> },
    { id: 'keys', label: 'store.keys', shown: app.secrets.length + app.keys.length > 0, body: () => <KeysTab app={app} /> },
    { id: 'opens', label: 'store.opens', shown: app.opens.length > 0, body: () => <DefaultFor app={app} /> },
    { id: 'begins', label: 'store.begins', shown: app.begins.length > 0, body: () => <DefaultBegins app={app} /> },
    { id: 'versions', label: 'store.versions', shown: app.versions.length > 0, body: () => <AppVersions app={app} readOnly={isManaged(app)} /> },
  ]
  return all.filter((tab) => tab.shown)
}

function Header({ app }: { app: AdminAppView }) {
  const t = useT()
  const [removing, setRemoving] = useState(false)
  const { card } = app
  const isFree = !isManaged(app)
  return (
    <div className="flex min-w-0 flex-wrap items-center gap-4">
      <AppMark card={card} />
      <div className="min-w-48 flex-1">
        <PageTitle size="lg">{card.name}</PageTitle>
        <p className="flex items-center gap-2 text-sm text-muted-foreground">
          <StatusChip label={t(app.isEnabled ? 'store.active' : 'store.off')} tone={app.isEnabled ? 'success' : 'neutral'} />
          {t('store.version')} {app.installedVersion}
        </p>
        <Origin publisher={app.publisher} source={app.source} />
      </div>
      <div className="flex shrink-0 items-center gap-3">
        {card.openUrl ? (
          <Button variant="outlined" href={card.openUrl}>
            {t('store.open')}
          </Button>
        ) : null}
        {isFree && !app.isEnabled ? (
          <Button variant="outlined" onClick={() => setRemoving(true)}>
            {t('store.uninstall')}
          </Button>
        ) : null}
        {removing ? <RemoveAppDialog id={card.id} name={card.name} keepsOnDevices={mayKeepOnDevices(app)} onClose={() => setRemoving(false)} /> : null}
        {isFree ? <OnSwitch app={app} /> : null}
      </div>
    </div>
  )
}

export default function App({ app, installations }: { app: AdminAppView; installations: InstallationView[] }) {
  const t = useT()
  const url = new URL(usePage().url, 'http://local')
  const tabs = tabsOf(app)
  const active = tabs.find((tab) => tab.id === url.searchParams.get('tab')) ?? tabs[0]
  const id = app.card.id
  const problem = problemOf(app.card, t)
  const trail = [
    { id: 'admin', label: t('app.admin'), href: '/admin' },
    { id: 'apps', label: t('store.appsCrumb'), href: '/store?section=installed' },
    { id: 'app', label: app.card.name },
  ]
  return (
    <Page tab={app.card.name}>
      <div className="mx-auto flex w-full max-w-240 min-w-0 flex-col gap-4 md:py-4">
        <Crumbs items={trail} label={t('store.crumbs')} />
        <Header app={app} />
        <ManagedApp app={{ id, name: app.card.name, turnedOff: app.turnedOff }} management={app.management} />
        <Installations list={installations} about={id} />
        <Withdrawn app={app} />
        <AuthorQuestion id={id} name={app.card.name} question={app.authorQuestion} />
        {active?.id === 'settings' || isPreparing(installations, id) ? null : <AppNeeds id={id} name={app.card.name} needs={app.card.needs} />}
        {problem ? <Callout action={app.card.cannotStart ? <CardAction card={app.card} /> : null}>{problem}</Callout> : null}
        {app.worksWithout.map((name) => (
          <Callout key={name}>{t('store.worksWithout', { name })}</Callout>
        ))}
        <TurnedOff id={id} app={app.card.name} entries={toldBeside(app.management.stop, app.turnedOff)} readOnly={isManaged(app)} />
        {app.card.state === 'update' && !isManaged(app) ? (
          <Callout title={t('store.available', { version: app.card.version })}>
            <Button variant="filled" href={`${appHref(id)}?install=true`}>
              {t('store.update')}
            </Button>
          </Callout>
        ) : null}
        {active ? (
          <>
            <div className="border-b border-border">
              <TabLinks tabs={tabs.map((tab) => ({ id: tab.id, label: t(tab.label), href: `${url.pathname}?tab=${tab.id}` }))} active={active.id} label={app.card.name} />
            </div>
            {active.body()}
          </>
        ) : null}
      </div>
    </Page>
  )
}
