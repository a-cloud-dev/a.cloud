import { Head } from '@inertiajs/react'
import type { ReactNode } from 'react'
import type { InstallationView, StoreCardView, StorePageView } from '@/types/api'
import SuiteLayout from '@/layouts/SuiteLayout'
import { AppShelf, category, categoryHref, Highlight, Installations, RemovedApps } from '@/features/store/light'
import { useT, type Translator } from '@/i18n'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Empty } from '@/ui/Empty'
import { Page } from '@/ui/Page'
import { useIsPhone } from '@/ui/hooks/useMediaQuery'
import { Section } from '@/ui/Section'

function heading(t: Translator, view: StorePageView): string {
  if (view.query !== '') return t('store.results', { query: view.query })
  if (view.category !== null) return category(t, view.category).label
  return t(view.section === 'installed' ? 'store.installed' : view.section === 'updates' ? 'store.updates' : 'store.discover')
}

function Shelves({ view }: { view: StorePageView }) {
  const t = useT()
  const listed = view.apps.filter((card) => card.id !== view.highlight?.id)
  const grouped: [string, StoreCardView[]][] = view.categories.map((id) => [id, listed.filter((card) => card.category === id)])
  const loose = listed.filter((card) => card.category === '')
  return (
    <>
      {grouped.map(([id, cards]) =>
        cards.length === 0 ? null : (
          <Section key={id} title={category(t, id).label} actions={<Button flush href={categoryHref(id)} aria-label={`${t('store.seeAll')}: ${category(t, id).label}`}>{t('store.seeAll')}</Button>}>
            <AppShelf cards={cards} />
          </Section>
        ),
      )}
      {loose.length === 0 ? null : <AppShelf cards={loose} />}
    </>
  )
}

export default function Store({ view, installations }: { view: StorePageView; installations: InstallationView[] }) {
  const t = useT()
  const isFront = view.section === 'discover' && view.category === null && view.query === ''
  const phone = useIsPhone()
  const title = heading(t, view)
  const headed = !isFront || !view.highlight || phone
  return (
    <Page title={headed ? (isFront && phone ? t('store.title') : title) : undefined}>
      <Head title={`${title} - ${t('store.title')}`} />
      <div className="mx-auto flex w-full max-w-240 min-w-0 flex-col gap-6 md:py-4">
        {view.unreachable.length === 0 ? null : <Callout tone="warning">{t('store.unreachable', { names: view.unreachable.join(', ') })}</Callout>}
        <Installations list={installations} />
        {view.highlight ? <Highlight card={view.highlight} level={headed ? 'h2' : 'h1'} /> : null}
        {view.apps.length === 0 ? <Empty title={t(view.section === 'updates' ? 'store.emptyUpdates' : 'store.empty')} /> : isFront ? <Shelves view={view} /> : <AppShelf cards={view.apps} />}
        <RemovedApps apps={view.removed} />
      </div>
    </Page>
  )
}

Store.layout = (page: ReactNode) => <SuiteLayout>{page}</SuiteLayout>
