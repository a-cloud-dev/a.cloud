import { Head, router, usePage } from '@inertiajs/react'
import type { ReactNode } from 'react'
import type { InstallationView, StoreAppView, StorePictureView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { AppMark, AppNeeds, appHref, CardAction, category, categoryHref, InstallDialog, Installations, isPreparing, PermissionList } from '@/features/store/light'
import { useLocale, useT } from '@/i18n'
import { PageTitle } from '@/ui/PageHead'
import { Button } from '@/ui/Button'
import { Crumbs } from '@/ui/Crumbs'
import { Page } from '@/ui/Page'
import { Section } from '@/ui/Section'
import { Gallery } from '@/ui/Gallery'
import { Clip } from '@/ui/Picture'
import { Properties, Property } from '@/ui/kit/Properties'

function languageNames(codes: readonly string[], locale: string): string {
  const names = new Intl.DisplayNames([locale], { type: 'language' })
  return codes.map((code) => names.of(code) ?? code).join(', ')
}

function Facts({ app }: { app: StoreAppView }) {
  const t = useT()
  const locale = useLocale()
  return (
    <div className="border-y border-border py-2">
      <Properties>
        {app.card.category === '' ? null : <Property label={t('store.category')}>{category(t, app.card.category).label}</Property>}
        <Property label={t('store.version')}>{app.card.version}</Property>
        {app.publisher === '' ? null : <Property label={t('store.publisher')}>{app.publisher}</Property>}
        {app.languages.length === 0 ? null : <Property label={t('store.languages')}>{languageNames(app.languages, locale)}</Property>}
        {app.licencesUrl === null ? null : (
          <Property label={t('store.licences')}>
            <a href={app.licencesUrl} target="_blank" rel="noopener noreferrer" className="underline underline-offset-2">
              {t('store.licencesOf')}
            </a>
          </Property>
        )}
      </Properties>
    </div>
  )
}

function Pictures({ name, shots, video }: { name: string; shots: readonly StorePictureView[]; video: string | null }) {
  const t = useT()
  if (shots.length === 0 && video === null) return null
  return (
    <Gallery
      pictures={shots.map((shot) => ({ src: shot.url, alt: shot.alt }))}
      lead={video === null ? undefined : <Clip src={video} label={t('store.video')} />}
      labels={{
        list: t('store.screenshots'),
        title: t('store.screenshotsOf', { name }),
        close: t('store.closePicture'),
        previous: t('store.previousPicture'),
        next: t('store.nextPicture'),
        open: (position) => t('store.openPicture', { position, total: shots.length }),
      }}
    />
  )
}

function About({ app }: { app: StoreAppView }) {
  const t = useT()
  return (
    <div className="flex min-w-0 flex-col gap-6">
      {app.description === '' ? null : (
        <Section title={t('store.about')}>
          <p className="max-w-160 whitespace-pre-line text-muted-foreground">{app.description}</p>
        </Section>
      )}
      {app.releases.length === 0 ? null : (
        <Section title={t('store.whatsNew')}>
          {app.releases.map((release) => (
            <div key={release.version}>
              <p className="text-sm font-medium">
                {release.version} <span className="font-normal text-muted-foreground">{release.date}</span>
              </p>
              <ul className="m-0 list-disc pl-5 text-sm text-muted-foreground">
                {release.entries.map((entry) => (
                  <li key={entry}>{entry}</li>
                ))}
              </ul>
            </div>
          ))}
        </Section>
      )}
    </div>
  )
}

export default function App({ app, installations }: { app: StoreAppView; installations: InstallationView[] }) {
  const t = useT()
  const isAdmin = usePage().props.me?.isAdmin === true
  const { card } = app
  const trail = [
    { id: 'store', label: t('store.title'), href: '/store' },
    ...(card.category === '' ? [] : [{ id: 'category', label: category(t, card.category).label, href: categoryHref(card.category) }]),
    { id: 'app', label: card.name },
  ]
  return (
    <Page>
      <Head title={card.name} />
      <div className="mx-auto flex w-full max-w-240 min-w-0 flex-col gap-6 md:py-4">
        <Crumbs items={trail} label={t('store.crumbs')} />
        <div className="flex min-w-0 flex-wrap items-center gap-4">
          <AppMark card={card} size="lg" />
          <div className="min-w-48 flex-1">
            <PageTitle>{card.name}</PageTitle>
            <p className="text-base text-muted-foreground">{card.summary}</p>
          </div>
          <div className="flex shrink-0 gap-2">
            {isAdmin && card.state !== 'available' ? (
              <Button variant="outlined" href={`/admin/apps/${encodeURIComponent(card.id)}`}>
                {t('store.manage')}
              </Button>
            ) : null}
            {isPreparing(installations, card.id) ? null : <CardAction card={card} primary />}
          </div>
        </div>
        <Installations list={installations} about={card.id} />
        <AppNeeds id={card.id} name={card.name} needs={card.needs} />
        <Pictures name={card.name} shots={app.screenshots} video={app.videoUrl} />
        <div className="grid min-w-0 items-start gap-6 lg:grid-cols-5">
          <div className="min-w-0 lg:col-span-3">
            <About app={app} />
          </div>
          <Section title={t('store.allows')} className="lg:col-span-2">
            <PermissionList entries={app.permissions} />
          </Section>
        </div>
        <Facts app={app} />
      </div>
      {app.offer ? <InstallDialog key={card.id} id={card.id} name={card.name} offer={app.offer} isUpdate={card.state === 'update'} onClose={() => router.visit(appHref(card.id), { preserveScroll: true, replace: true })} /> : null}
    </Page>
  )
}

App.layout = (page: ReactNode) => <SuiteLayout>{page}</SuiteLayout>
