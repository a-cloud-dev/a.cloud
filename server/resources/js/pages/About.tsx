import type { ReactNode } from 'react'
import { Head, usePage } from '@inertiajs/react'
import type { AboutView } from '@/types/api'
import { AuthLayout } from '@/features/auth/light'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Properties, Property } from '@/ui/kit/Properties'

export const LICENCES = '/about/licences'

function Texts({ href, children }: { href: string; children: ReactNode }) {
  return (
    <a href={href} target="_blank" rel="noopener noreferrer" className="underline underline-offset-2">
      {children}
    </a>
  )
}

export default function About({ about }: { about: AboutView }) {
  const t = useT()
  const isSignedIn = Boolean(usePage<{ me?: unknown }>().props.me)
  return (
    <AuthLayout title={t('about.title')} subtitle={t('about.body')} isAbout>
      <Head title={t('about.title')} />
      <Properties>
        <Property label={t('about.version')}>{about.version}</Property>
        <Property label={t('about.licence')}>AGPL-3.0-or-later</Property>
        <Property label={t('about.source')} href={about.sourceUrl}>
          {t('about.sourceLink')}
        </Property>
        <Property label={t('about.others')}>
          <Texts href={LICENCES}>{t('about.licences')}</Texts>
        </Property>
        {about.apps.length > 0 ? (
          <Property label={t('about.apps')}>
            <ul className="grid gap-2 py-2">
              {about.apps.map((app) => (
                <li key={app.href}>
                  <Texts href={app.href}>{t('about.licencesOf', { name: app.name })}</Texts>
                </li>
              ))}
            </ul>
          </Property>
        ) : null}
      </Properties>
      {isSignedIn ? (
        <Button variant="outlined" href="/">
          {t('error.home')}
        </Button>
      ) : null}
    </AuthLayout>
  )
}
