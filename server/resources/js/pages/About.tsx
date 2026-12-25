import { Head, usePage } from '@inertiajs/react'
import type { AboutView } from '@/types/api'
import { AuthLayout } from '@/features/auth/light'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Properties, Property } from '@/ui/kit/Properties'

export const LICENCES = '/about/licences'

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
          <a href={LICENCES} target="_blank" rel="noopener noreferrer" className="underline underline-offset-2">
            {t('about.licences')}
          </a>
        </Property>
      </Properties>
      {isSignedIn ? (
        <Button variant="outlined" href="/">
          {t('error.home')}
        </Button>
      ) : null}
    </AuthLayout>
  )
}
