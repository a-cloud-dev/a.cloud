import { useState, type ReactNode } from 'react'
import { router, usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { endSearching, useAppBar } from '@/ui/hooks/appBar'
import { useKeyboardOpen } from '@/ui/hooks/useKeyboardOpen'
import { setNavCloser } from '@/ui/hooks/slot'
import { useLoadOnChange } from '@/ui/hooks/useLoadOnChange'
import { useNavigating } from '@/ui/hooks/useNavigating'
import { useIsPhone, useIsSmall, useIsTablet } from '@/ui/hooks/useMediaQuery'
import { Drawer } from '@/ui/Drawer'
import { NavSection } from '@/ui/kit/NavSection'
import { NavItem } from '@/ui/NavItem'
import type { NavMode, NavTab } from '@/ui/hooks/appBar'
import { SideColumn } from './SideColumn'
import { useSideBar } from './useSideBar'
import { Brand } from './Brand'
import { InstanceMark } from './InstanceMark'
import { AppSwitcher, type SwitcherApp } from './AppSwitcher'
import { BottomNav, type BottomItem } from './BottomNav'
import { BarEnd, SkipLink, TopBar } from './Header'
import { BarActions } from './BarActions'
import { BarSearch } from './BarSearch'
import { FileBar } from './FileBar'
import { Assistant } from './Assistant'
import { RoundCreate, SideCreate, useHasCreate } from './CreateMenu'
import { Overlays } from './Overlays'
import { UserMenu } from './UserMenu'
import { ArrowLeftIcon, MenuIcon, SettingsIcon } from 'lucide-react'

type Props = {
  app: SwitcherApp
  apps: readonly SwitcherApp[]
  nav: ReactNode
  contribute?: ReactNode
  search?: ReactNode
  bottomItems?: readonly BottomItem[]
  children: ReactNode
  canCreate?: boolean
  planned?: readonly NavTab[]
  side?: NavMode
}

export function Shell({ canCreate = true, app, apps, nav, contribute, search, bottomItems, planned, side, children }: Props) {
  const t = useT()
  const { url, props } = usePage()
  const wide = !useIsTablet()
  const phone = useIsPhone()
  const [openAt, setOpenAt] = useState<string | null>(null)
  const [collapsed, setCollapsed] = useState(false)
  const drawerOpen = openAt === url
  useLoadOnChange('nav-closer', () => setNavCloser(() => setOpenAt(null)))
  const navigating = useNavigating()
  const { settings, filled, file, searching } = useAppBar()
  const small = useIsSmall()
  const typing = useKeyboardOpen()
  const canStart = useHasCreate()
  const me = props.me
  const bar = useSideBar({ declared: side, planned, suite: bottomItems, wide, phone, collapsed })
  const round = small && Boolean(me) && canCreate && canStart && !file && (!bar.column || collapsed)
  const sidebar = (
    <>
      {me && canCreate ? <SideCreate /> : null}
      {nav}
    </>
  )
  return (
    <div data-app={app.id} data-round-action={round || undefined} className="group/shell flex h-dvh flex-col bg-background text-foreground">
      <SkipLink />
      <TopBar busy={navigating}>
        {file ? (
          <FileBar file={file} app={app} apps={apps} me={me} phone={phone} settings={settings} />
        ) : small && searching ? (
          <>
            <IconButton icon={ArrowLeftIcon} label={t('common.back')} onClick={endSearching} tipAlign="start" />
            <BarSearch open>{search}</BarSearch>
          </>
        ) : (
          <>
            <IconButton icon={MenuIcon} label={t('app.menu')} onClick={() => (bar.column ? setCollapsed(!collapsed) : setOpenAt(drawerOpen ? null : url))} aria-expanded={bar.column ? !collapsed : drawerOpen} tipAlign="start" />
            <InstanceMark />
            {phone && !filled && app.id.startsWith('plugin:') ? <span role="img" aria-label={app.label} className="inline-flex shrink-0">{app.icon}</span> : null}
            {phone && !filled ? null : <Brand icon={app.icon} name={app.label} href={app.href} />}
            {me ? <BarSearch>{search}</BarSearch> : null}
            <BarEnd>
              {me ? <BarActions create={canCreate && (!bar.column || collapsed)} /> : null}
              {me && !phone ? <IconButton icon={SettingsIcon} label={settings ? t('app.settingsOf', { app: app.label }) : t('app.settings')} onClick={settings ?? (() => router.visit('/account'))} /> : null}
              {me ? <AppSwitcher apps={apps} current={app.id} /> : null}
              {me ? <UserMenu me={me} /> : null}
            </BarEnd>
          </>
        )}
      </TopBar>
      <div className="group/body relative flex min-h-0 flex-1">
        {bar.column && !collapsed ? <SideColumn strip={bar.strip} create={Boolean(me) && canCreate} nav={nav} /> : null}
        {bar.column ? null : (
          <Drawer open={drawerOpen} onOpenChange={(open) => setOpenAt(open ? url : null)} title={app.label}>
            {sidebar}
            {bar.moved.length > 0 ? (
              <NavSection>
                {bar.moved.map((item) => (
                  <NavItem key={item.href} {...item} />
                ))}
              </NavSection>
            ) : null}
          </Drawer>
        )}
        <main id="main" tabIndex={-1} className="min-h-0 min-w-0 flex-1 overflow-hidden bg-background outline-none">
          {children}
        </main>
        {me ? <Assistant /> : null}
        {round && !typing ? <RoundCreate /> : null}
      </div>
      {phone && bar.bottom && !file ? <BottomNav items={bar.bottom} label={t('app.bottomNav')} /> : null}
      {me ? <Overlays /> : null}
      {contribute}
    </div>
  )
}
