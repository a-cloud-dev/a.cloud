import type { StoreAppView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Item, List } from '@/ui/List'
import { Section } from '@/ui/Section'
import { appHref } from './CardAction'

export function Sources({ app }: { app: StoreAppView }) {
  const t = useT()
  if (app.sources.length === 0) return null
  return (
    <Section title={t('store.sources')} hint={t('store.sourcesHint')}>
      <List label={t('store.sources')}>
        {app.sources.map((source) => (
          <Item
            key={source.registryId}
            title={source.name}
            description={[source.url, source.publisher, source.version].filter(Boolean).join(' · ')}
            trailing={
              <Button variant="outlined" href={`${appHref(app.card.id)}?source=${encodeURIComponent(source.registryId)}&install=true`} aria-label={t('store.installFrom', { name: app.card.name, source: source.name })}>
                {t('store.install')}
              </Button>
            }
          />
        ))}
      </List>
    </Section>
  )
}
