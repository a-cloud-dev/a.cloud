import { Suspense, type ReactNode } from 'react'
import { Head, usePage } from '@inertiajs/react'
import { appForPath, suiteBottom } from '@/apps/registry'
import { markUrl } from '@/apps/icons'
import { useLauncher } from '@/apps/launcher'
import { Shell, type SwitcherApp } from '@/features/shell'
import { useT } from '@/i18n'
import type { UnopenedFile } from '@/types/api'
import type { PluginRef } from '@/remote/host/session'
import { PluginNavigation, PluginWindows } from '@/remote/host/light'
import { PluginNav, pluginTabs } from './pluginShell'
import { NavSlot } from '@/apps/NavSlot'
import { currentEntry, entryApp, pluginApp, useAppLookup } from '@/apps/installed'
import { Reader } from '@/remote/host/reader'

const marked = (apps: readonly SwitcherApp[], app: SwitcherApp) => apps.find((one) => one.id === app.id) ?? app

export default function SuiteLayout({ children }: { children: ReactNode }) {
  const t = useT()
  const { url, props, component } = usePage<{ plugin?: PluginRef; outdated?: string; preparing?: string; unopened?: UnopenedFile }>()
  const path = new URL(url, 'http://local').pathname
  const isPlugin = component === 'plugins/View'
  const page = isPlugin ? props.plugin : undefined
  const lookup = useAppLookup()
  const missing = isPlugin ? (props.outdated ?? props.preparing ?? props.unopened?.app) : undefined
  const absent = missing === undefined ? undefined : lookup(missing)
  const own = page ?? absent
  const app = appForPath(path)
  const { apps, describe } = useLauncher()
  const entry = own ? currentEntry(lookup(own.id).apps, path) : undefined
  const { Nav, Search, Contribute, Extras } = app
  return (
    <>
      <Head>
        <link head-key="favicon" rel="icon" type="image/svg+xml" href={markUrl()} />
      </Head>
      <Shell
        app={own ? marked(apps, entry ? entryApp(own.id, entry) : pluginApp(own)) : describe(app)}
        canCreate={app.hasNoCreate !== true}
        apps={apps}
        planned={page ? pluginTabs(page, path) : undefined}
        side={absent ? 'none' : page?.side}
        nav={
          absent ? null : page ? (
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
