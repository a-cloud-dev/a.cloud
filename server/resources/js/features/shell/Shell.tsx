import { useState, type ReactNode } from 'react'
import { router, usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { useAppBar } from '@/ui/hooks/appBar'
import { setNavCloser } from '@/ui/hooks/slot'
import { useLoadOnChange } from '@/ui/hooks/useLoadOnChange'
import { useNavigating } from '@/ui/hooks/useNavigating'
import { useIsPhone, useIsTablet } from '@/ui/hooks/useMediaQuery'
import { Drawer } from '@/ui/Drawer'
import { ResizablePane } from '@/ui/ResizablePane'
import { Brand } from './Brand'
import { InstanceMark } from './InstanceMark'
import { AppSwitcher, type SwitcherApp } from './AppSwitcher'
import { BottomNav, type BottomItem } from './BottomNav'
import { BarEnd, SkipLink, TopBar } from './Header'
import { BarActions } from './BarActions'
import { BarSearch } from './BarSearch'
import { CompanionRail } from './CompanionRail'
import { CreateGallery, SideCreate } from './CreateMenu'
import { Overlays } from './Overlays'
import { UserMenu } from './UserMenu'
import { MenuIcon, SettingsIcon } from 'lucide-react'

type Props = {
  app: SwitcherApp
  apps: readonly SwitcherApp[]
  nav: ReactNode
  contribute?: ReactNode
  search?: ReactNode
  bottomItems?: readonly BottomItem[]
  children: ReactNode
  canCreate?: boolean
}

export function Shell({ canCreate = true, app, apps, nav, contribute, search, bottomItems, children }: Props) {
  const t = useT()
  const { url, props } = usePage()
  const wide = !useIsTablet()
  const phone = useIsPhone()
  const [openAt, setOpenAt] = useState<string | null>(null)
  const [collapsed, setCollapsed] = useState(false)
  const drawerOpen = openAt === url
  useLoadOnChange('nav-closer', () => setNavCloser(() => setOpenAt(null)))
  const navigating = useNavigating()
  const { settings } = useAppBar()
  const me = props.me
  const sidebar = (
    <>
      {me && canCreate ? <SideCreate /> : null}
      {nav}
    </>
  )
  return (
    <div data-app={app.id} className="flex h-dvh flex-col bg-background text-foreground">
      <SkipLink />
      <TopBar busy={navigating}>
        <IconButton icon={MenuIcon} label={t('app.menu')} onClick={() => (wide ? setCollapsed(!collapsed) : setOpenAt(drawerOpen ? null : url))} aria-expanded={wide ? !collapsed : drawerOpen} tipAlign="start" />
        <InstanceMark />
        {phone && app.id.startsWith('plugin:') ? <span role="img" aria-label={app.label} className="inline-flex shrink-0">{app.icon}</span> : null}
        {phone ? null : <Brand icon={app.icon} name={app.label} href={app.href} />}
        {me ? <BarSearch>{search}</BarSearch> : null}
        <BarEnd>
          {me ? <BarActions create={canCreate && (!wide || collapsed)} /> : null}
          {me && !phone ? <IconButton icon={SettingsIcon} label={settings ? t('app.settingsOf', { app: app.label }) : t('app.settings')} onClick={settings ?? (() => router.visit('/account'))} /> : null}
          {me ? <AppSwitcher apps={apps} current={app.id} counts={{ mail: props.badges?.mail ?? 0, chat: props.badges?.chat ?? 0 }} /> : null}
          {me ? <UserMenu me={me} /> : null}
        </BarEnd>
      </TopBar>
      <div className="group/body flex min-h-0 flex-1">
        {wide && !collapsed ? (
          <ResizablePane
            storageKey="sidenav"
            side="left"
            defaultWidth={224}
            minWidth={180}
            maxWidth={380}
            data-tw
            className="border-r border-border bg-sidebar group-has-data-full-page-editor/body:hidden"
          >
            <div className="scroll-thin flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto p-2 pb-4">{sidebar}</div>
          </ResizablePane>
        ) : null}
        {wide ? null : (
          <Drawer open={drawerOpen} onOpenChange={(open) => setOpenAt(open ? url : null)} title={app.label}>
            {sidebar}
          </Drawer>
        )}
        <main id="main" tabIndex={-1} className="min-h-0 min-w-0 flex-1 overflow-hidden bg-background outline-none">
          {children}
        </main>
        {me ? <CompanionRail /> : null}
      </div>
      {phone && bottomItems ? <BottomNav items={bottomItems} label={t('app.bottomNav')} /> : null}
      {me ? <Overlays /> : null}
      {me ? <CreateGallery /> : null}
      {contribute}
    </div>
  )
}
