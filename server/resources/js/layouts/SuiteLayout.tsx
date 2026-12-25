import { Suspense, type ReactNode } from 'react'
import { Head, usePage } from '@inertiajs/react'
import { appForPath, suiteBottom } from '@/apps/registry'
import { markUrl } from '@/apps/icons'
import { useLauncher } from '@/apps/launcher'
import { Shell, type SwitcherApp } from '@/features/shell'
import { useT } from '@/i18n'
import type { PluginRef } from '@/remote/host/session'
import { PluginNavigation } from '@/remote/host/navigation'
import { PluginWindows } from '@/remote/host/windows'
import { PluginNav, pluginTabs } from './pluginShell'
import { NavSlot } from '@/apps/NavSlot'
import { currentEntry, entryApp, pluginApp, useInstalledApps } from '@/apps/installed'
import { Reader } from '@/remote/host/listColumn'

const marked = (apps: readonly SwitcherApp[], app: SwitcherApp) => apps.find((one) => one.id === app.id) ?? app

export default function SuiteLayout({ children }: { children: ReactNode }) {
  const t = useT()
  const { url, props, component } = usePage<{ plugin?: PluginRef }>()
  const path = new URL(url, 'http://local').pathname
  const page = component === 'plugins/View' ? props.plugin : undefined
  const app = appForPath(path)
  const { apps, describe } = useLauncher()
  const installed = useInstalledApps()
  const entry = page ? currentEntry(installed.find((one) => one.id === page.id)?.apps ?? [], path) : undefined
  const { Nav, Search, Contribute, Extras } = app
  return (
    <>
      <Head>
        <link head-key="favicon" rel="icon" type="image/svg+xml" href={markUrl()} />
      </Head>
      <Shell
        app={page ? marked(apps, entry ? entryApp(page.id, entry) : pluginApp(page)) : describe(app)}
        canCreate={app.hasNoCreate !== true}
        apps={apps}
        planned={page ? pluginTabs(page, path) : undefined}
        side={page?.side}
        nav={
          page ? (
            <>
              <PluginNav plugin={page} path={path} />
              <NavSlot />
            </>
          ) : (
            <Suspense fallback={null}>
              <Nav />
            </Suspense>
          )
        }
        contribute={Contribute ? <Contribute /> : undefined}
        search={Search && path !== '/files/home' ? <Search /> : undefined}
        bottomItems={suiteBottom(path, t)}
      >
        <Reader value={props.me?.id ?? 0}>{children}</Reader>
        {Extras ? <Extras /> : null}
        {page ? <PluginNavigation key={`${page.id}:navigation`} plugin={page} /> : null}
        {page ? <PluginWindows key={page.id} plugin={page} /> : null}
      </Shell>
    </>
  )
}
