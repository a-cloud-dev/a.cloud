import type { ReactNode } from 'react'
import { usePage } from '@inertiajs/react'
import { useT } from '@/i18n'
import { LogoMark } from '@/ui/Logo'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { AppSwitcher, type SwitcherApp } from './AppSwitcher'
import { BottomNav, type BottomItem } from './BottomNav'
import { Brand } from './Brand'
import { BarEnd, SkipLink, TopBar } from './Header'
import { BarActions } from './BarActions'
import { BarSearch } from './BarSearch'
import { Assistant } from './Assistant'
import { CreateGallery } from './CreateMenu'
import { Overlays } from './Overlays'
import { UserMenu } from './UserMenu'

type Props = { apps: readonly SwitcherApp[]; bottomItems: readonly BottomItem[]; children: ReactNode }

export function HomeShell({ apps, bottomItems, children }: Props) {
  const t = useT()
  const { props } = usePage()
  const phone = useIsPhone()
  const me = props.me
  return (
    <div data-app="home" className="flex h-dvh flex-col bg-background text-foreground">
      <SkipLink />
      <TopBar>
        <Brand icon={<LogoMark size={28} />} name={props.product} href="/home" />
        {me ? <BarSearch /> : null}
        <BarEnd>
          {me ? <BarActions create /> : null}
          {me ? <AppSwitcher apps={apps} current="home" /> : null}
          {me ? <UserMenu me={me} /> : null}
        </BarEnd>
      </TopBar>
      <div className="flex min-h-0 flex-1">
        <main id="main" tabIndex={-1} className="min-h-0 min-w-0 flex-1 overflow-hidden bg-background outline-none">
          {children}
        </main>
        {me ? <Assistant /> : null}
      </div>
      {me ? <Overlays /> : null}
      {me ? <CreateGallery /> : null}
      {phone ? <BottomNav items={bottomItems} label={t('app.bottomNav')} /> : null}
    </div>
  )
}
