import { Suspense, type ReactNode } from 'react'
import { Head, usePage } from '@inertiajs/react'
import { APPS, appForPath, pluginSwitcherApps, suiteBottom, visibleApps } from '@/apps/registry'
import { AppIcon, markUrl } from '@/apps/icons'
import { Shell, type SwitcherApp } from '@/features/shell'
import { useT } from '@/i18n'
import { cn } from '@/ui/cn'
import { accessStateFor } from '@/ui/useAccess'
import { APP_SIGNALS, SIGNAL_TEXT } from '@/ui/theme/signal'

export default function SuiteLayout({ children }: { children: ReactNode }) {
  const t = useT()
  const { url, props } = usePage()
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
      icon: (
        <span className={cn('inline-flex *:text-inherit', SIGNAL_TEXT[APP_SIGNALS[entry.id] ?? 'indigo'])}>
          <AppIcon app={entry.id} />
        </span>
      ),
    }
  }
  const { Nav, Search, Contribute, Extras } = app
  const pluginApps = pluginSwitcherApps(props.pluginApps, props.access)
  const activePlugin = path.startsWith('/apps/')
    ? pluginApps.find((entry) => path === entry.href || path.startsWith(`${entry.href}/`))
    : undefined
  return (
    <>
      <Head>
        <link head-key="favicon" rel="icon" type="image/svg+xml" href={markUrl()} />
      </Head>
      <Shell
        app={activePlugin ?? describe(app)}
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
