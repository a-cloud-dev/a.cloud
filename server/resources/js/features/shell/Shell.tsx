import { useState, type ReactNode } from 'react'
import { router, usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import { IconButton } from '@/ui/Button'
import { endSearching, useAppBar } from '@/ui/appBar'
import { useKeyboardOpen } from '@/ui/hooks/useKeyboardOpen'
import { timesNavClosed } from '@/ui/slot'
import { useStore } from '@/store'
import { useNavigating } from '@/ui/hooks/useNavigating'
import { TABLET_QUERY, useIsPhone, useMediaQuery } from '@/ui/hooks/useMediaQuery'
import { Drawer } from '@/ui/Drawer'
import { NavSection } from '@/ui/kit/NavSection'
import { NavAction, NavItem } from '@/ui/NavItem'
import type { NavMode, NavTab } from '@/ui/appBar'
import { SideColumn } from './SideColumn'
import { unreadIn, useSideBar } from './useSideBar'
import { AppSwitcher, type SwitcherApp } from './AppSwitcher'
import { BottomNav, type BottomItem } from './BottomNav'
import { SkipLink, TopBar } from './Header'
import { BarActions } from './BarActions'
import { BarSearch } from './BarSearch'
import { FileBar } from './FileBar'
import { PageBar } from './PageBar'
import { Assistant } from './Assistant'
import { RoundCreate, SideCreate, useHasCreate } from './CreateMenu'
import { Overlays } from './Overlays'
import { UserMenu } from './UserMenu'
import { ArrowLeftIcon, MenuIcon, SettingsIcon } from 'lucide-react'
import { PageMain } from '@/ui/PageMain'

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
  const wide = !useMediaQuery(TABLET_QUERY)
  const phone = useIsPhone()
  const [collapsed, setCollapsed] = useState(false)
  const [openAt, setOpenAt] = useState<string | null>(null)
  const here = `${url} ${useStore(timesNavClosed)}`
  const drawerOpen = openAt === here
  const navigating = useNavigating()
  const { settings, file, page, searching } = useAppBar()
  const typing = useKeyboardOpen()
  const canStart = useHasCreate()
  const me = props.me
  const bar = useSideBar({ declared: side, planned, suite: bottomItems, wide, phone, collapsed })
  const footed = phone && settings !== null && nav !== null && !page?.back
  const given = phone && settings && !footed ? { label: t('app.settingsOf', { app: app.label }), open: settings } : undefined
  const round = phone && Boolean(me) && canCreate && canStart && !file && (!bar.column || collapsed)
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
        ) : phone && searching ? (
          <>
            <IconButton icon={ArrowLeftIcon} label={t('common.back')} onClick={endSearching} tipAlign="start" />
            <BarSearch open>{search}</BarSearch>
          </>
        ) : (
          <PageBar
            app={app}
            apps={apps}
            me={me}
            phone={phone}
            settings={given}
            unread={phone && page?.back ? unreadIn(bar.bottom) : 0}
            search={search}
            menu={nav === null ? null : <IconButton icon={MenuIcon} label={t('app.menu')} onClick={() => (bar.column ? setCollapsed(!collapsed) : setOpenAt(drawerOpen ? null : here))} aria-expanded={bar.column ? !collapsed : drawerOpen} tipAlign="start" />}
          >
            {({ short }) => (
              <>
                {me ? <BarActions create={canCreate && (!bar.column || collapsed)} short={short} /> : null}
                {me && !phone ? <IconButton icon={SettingsIcon} label={settings ? t('app.settingsOf', { app: app.label }) : t('app.settings')} onClick={settings ?? (() => router.visit('/account'))} /> : null}
                {me ? <AppSwitcher apps={apps} current={app.id} /> : null}
                {me ? <UserMenu me={me} settings={given} /> : null}
              </>
            )}
          </PageBar>
        )}
      </TopBar>
      <div className="group/body relative flex min-h-0 flex-1">
        {bar.column && !collapsed ? <SideColumn strip={bar.strip} create={Boolean(me) && canCreate} nav={nav} /> : null}
        {bar.column ? null : (
          <Drawer open={drawerOpen} onClose={() => setOpenAt(null)} title={app.label}>
            {sidebar}
            {bar.moved.length > 0 ? (
              <NavSection>
                {bar.moved.map((item) => (
                  <NavItem key={item.href ?? item.label} {...item} />
                ))}
              </NavSection>
            ) : null}
            {footed ? (
              <div className="mt-auto border-t border-border pt-2">
                <NavAction
                  icon={SettingsIcon}
                  label={t('app.settingsOf', { app: app.label })}
                  onClick={() => {
                    setOpenAt(null)
                    settings()
                  }}
                />
              </div>
            ) : null}
          </Drawer>
        )}
        <PageMain>{children}</PageMain>
        {me ? <Assistant /> : null}
        {round && !typing ? <RoundCreate key={url} /> : null}
      </div>
      {phone && bar.bottom && !file && !page?.back ? <BottomNav items={bar.bottom} label={t('app.bottomNav')} /> : null}
      {me ? <Overlays /> : null}
      {contribute}
    </div>
  )
}
