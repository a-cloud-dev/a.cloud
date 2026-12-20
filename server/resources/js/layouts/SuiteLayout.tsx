import { Suspense, type ReactNode } from 'react'
import { Head, usePage } from '@inertiajs/react'
import type { PluginEditorPageView } from '@/types/api'
import { urls } from '@/http/url'
import { isHeadlessDesign } from '@/apps/designEngine'
import { APPS, appForPath, pluginSwitcherApps, suiteBottom, visibleApps } from '@/apps/registry'
import { AppIcon, markUrl } from '@/apps/icons'
import { Shell, type SwitcherApp } from '@/features/shell'
import { useT } from '@/i18n'
import { accessStateFor } from '@/ui/useAccess'

export default function SuiteLayout({ children }: { children: ReactNode }) {
  const t = useT()
  const { url, props, component } = usePage<{ view?: PluginEditorPageView }>()
  const view = component === 'plugins/Editor' ? props.view : undefined
  if (isHeadlessDesign(view?.editor)) return <>{children}</>
  const path = new URL(url, 'http://local').pathname
  const app = appForPath(path)
  const isAdmin = props.me?.isAdmin === true
  const describe = (entry: (typeof APPS)[number]): SwitcherApp => {
    const state = accessStateFor(props.access, entry.id)
    return {
      id: entry.id,
      href: entry.home,
      label: t(entry.label),
      locked: state.locked ? (state.zoneLabel ?? state.requiredZone ?? 'VPN') : undefined,
      icon: <AppIcon app={entry.id} />,
    }
  }
  const { Nav, Search, Contribute, Extras } = app
  const pluginApps = pluginSwitcherApps(props.pluginApps, props.access)
  const editorBrand = view ? pluginSwitcherApps([{
    id: view.editor.pluginId,
    name: view.editor.title,
    iconUrl: view.editor.iconUrl,
    href: view.parentId ? urls.folder(view.parentId) : '/files',
  }], props.access)[0] : undefined
  const activePlugin = path.startsWith('/apps/')
    ? pluginApps.find((entry) => path === entry.href || path.startsWith(`${entry.href}/`))
    : undefined
  return (
    <>
      <Head>
        <link head-key="favicon" rel="icon" type="image/svg+xml" href={markUrl()} />
      </Head>
      <Shell
        app={editorBrand ?? activePlugin ?? describe(app)}
        apps={[
          ...visibleApps(isAdmin, props.calls, props.instance?.disabledApps, props.access).map(describe),
          ...pluginApps,
        ]}
        nav={
          <Suspense fallback={null}>
            <Nav />
          </Suspense>
        }
        contribute={Contribute ? <Contribute /> : undefined}
        search={Search && path !== '/files/home' ? <Search /> : undefined}
        bottomItems={suiteBottom(path, t, { mail: props.badges?.mail, chat: props.badges?.chat })}
      >
        {children}
        {Extras ? <Extras /> : null}
      </Shell>
    </>
  )
}
