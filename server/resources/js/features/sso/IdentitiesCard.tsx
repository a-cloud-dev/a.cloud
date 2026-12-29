import { router } from '@inertiajs/react'
import type { SecurityOverview } from '@/types/api'
import { whenConfirmed } from '@/http/confirmation'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Item, List } from '@/ui/List'
import { LinkIcon } from 'lucide-react'
import { postConfirmed } from './postConfirmed'

export function IdentitiesCard({ security }: { security: SecurityOverview }) {
  const t = useT()
  const linked = security.identities.length
  if (linked === 0 && security.linkable.length === 0) return null
  return (
    <Card title={t('sso.identities.title')} description={t('sso.identities.body')}>
      {linked === 0 ? <p className="text-sm text-muted-foreground">{t('sso.identities.none')}</p> : null}
      {linked > 0 ? (
        <List plain label={t('sso.identities.title')}>
          {security.identities.map((identity) => (
            <Item
              key={identity.id}
              icon={LinkIcon}
              title={identity.provider}
              description={identity.email ?? undefined}
              actions={
                <Button variant="text" compact disabled={linked === 1 && !security.hasPassword} onClick={() => whenConfirmed((onError) => router.delete(`/account/identities/${identity.id}`, { preserveScroll: true, onError }))}>
                  {t('sso.identities.unlink')}
                </Button>
              }
            />
          ))}
        </List>
      ) : null}
      {security.linkable.length > 0 ? (
        <div className="flex flex-wrap gap-2">
          {security.linkable.map((provider) => (
            <Button key={provider.slug} variant="outlined" onClick={() => postConfirmed(`/account/sso/${provider.slug}/link`)}>
              {t('sso.identities.link', { name: provider.label })}
            </Button>
          ))}
        </div>
      ) : null}
    </Card>
  )
}
