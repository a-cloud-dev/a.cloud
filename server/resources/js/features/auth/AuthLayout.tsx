import type { ReactNode } from 'react'
import { Head, Link, usePage } from '@inertiajs/react'
import { LocaleSelect } from '@/i18n/LocaleSelect'
import { useT } from '@/i18n'
import { PageTitle } from '@/ui/PageHead'
import { IconButton } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { LogoMark } from '@/ui/Logo'
import { setThemePreference } from '@/ui/theme'
import { useResolvedTheme } from '@/ui/theme'
import { MoonIcon, SunIcon } from 'lucide-react'

type Props = { title: string; subtitle?: string; children: ReactNode; hero?: ReactNode; isAbout?: boolean }

export function AuthLayout({ title, subtitle, children, hero, isAbout = false }: Props) {
  const t = useT()
  const dark = useResolvedTheme() === 'dark'
  const instance = usePage().props.instance
  return (
    <div className="flex min-h-dvh flex-col items-center justify-center gap-4 bg-background px-4 py-6 text-foreground">
      <Head title={isAbout ? title : 'a.cloud'} />
      <main className="w-full max-w-sm">
        <Card className="rounded-lg p-2">
          <div className="grid gap-5">
            <div className="grid justify-items-center gap-2 text-center">
              <LogoMark size={40} src={instance?.logoVersion ? `/instance/logo?v=${instance.logoVersion}` : undefined} />
              {instance ? <p className="text-sm font-medium text-muted-foreground">{instance.name}</p> : null}
              <PageTitle>{title}</PageTitle>
              {subtitle ? <p className="text-sm text-muted-foreground">{subtitle}</p> : null}
              {hero}
            </div>
            {children}
          </div>
        </Card>
      </main>
      <footer className="flex items-center gap-2">
        <LocaleSelect />
        {isAbout ? null : (
          <Link href="/about" className="text-sm text-muted-foreground underline-offset-2 hover:underline">
            {t('about.title')}
          </Link>
        )}
        <IconButton icon={dark ? SunIcon : MoonIcon} label={dark ? t('theme.light') : t('theme.dark')} onClick={() => setThemePreference(dark ? 'light' : 'dark')} />
      </footer>
    </div>
  )
}
