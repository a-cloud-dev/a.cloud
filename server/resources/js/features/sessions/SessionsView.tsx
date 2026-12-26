import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { ConnectedAppView, SessionView } from '@/types/api'
import { AccountPage } from '@/features/account'
import { useFormat, useT } from '@/i18n'
import { deviceLabel, isMobileDevice } from '@/i18n/device'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { Item, List } from '@/ui/List'
import { StatusChip } from '@/ui/kit'
import { closes } from '@/ui/closes'
import { MonitorIcon, MonitorSmartphoneIcon, SmartphoneIcon } from 'lucide-react'

type Ask = 'others' | 'apps' | null

export function SessionsView({ sessions, apps }: { sessions: SessionView[]; apps: ConnectedAppView[] }) {
  const t = useT()
  const format = useFormat()
  const [ask, setAsk] = useState<Ask>(null)
  const others = sessions.filter((session) => !session.isCurrent).length
  return (
    <AccountPage title={t('sessions.title')} lead={t('sessions.lead')}>
      <Card
        title={t('sessions.browsers')}
        description={t('sessions.browsersBody')}
        actions={
          <Button variant="outlined" compact disabled={others === 0} onClick={() => setAsk('others')}>
            {t('sessions.endOthers')}
          </Button>
        }
      >
        {ask === 'others' ? (
          <InlineConfirm
            title={t('sessions.confirmOthers.title')}
            description={t('sessions.confirmOthers.body')}
            confirmLabel={t('sessions.endOthers')}
            cancelLabel={t('common.cancel')}
            onCancel={() => setAsk(null)}
            onConfirm={() => router.delete('/account/sessions', { preserveScroll: true, onFinish: () => setAsk(closes(ask)) })}
          />
        ) : null}
        <List plain label={t('sessions.browsers')}>
          {sessions.map((session) => (
            <Item
              key={session.id}
              icon={isMobileDevice(session.device) ? SmartphoneIcon : MonitorIcon}
              title={deviceLabel(t, session.device) ?? t('sessions.unknownDevice')}
              description={`${session.ip} · ${t('sessions.lastUse', { date: format.dateTime(session.lastSeenAt) })}`}
              trailing={session.isCurrent ? <StatusChip label={t('sessions.current')} tone="primary" /> : undefined}
              actions={
                session.isCurrent ? undefined : (
                  <Button variant="text" compact onClick={() => router.delete(`/account/sessions/${session.id}`, { preserveScroll: true })}>
                    {t('sessions.end')}
                  </Button>
                )
              }
            />
          ))}
        </List>
      </Card>
      <Card
        title={t('sessions.apps')}
        description={t('sessions.appsBody')}
        actions={
          <Button variant="outlined" compact disabled={apps.length === 0} onClick={() => setAsk('apps')}>
            {t('sessions.endAllApps')}
          </Button>
        }
      >
        {ask === 'apps' ? (
          <InlineConfirm
            title={t('sessions.confirmApps.title')}
            description={t('sessions.confirmApps.body')}
            confirmLabel={t('sessions.endAllApps')}
            cancelLabel={t('common.cancel')}
            onCancel={() => setAsk(null)}
            onConfirm={() => router.delete('/account/apps', { preserveScroll: true, onFinish: () => setAsk(closes(ask)) })}
          />
        ) : null}
        {apps.length === 0 ? (
          <p className="text-sm text-muted-foreground">{t('sessions.noApps')}</p>
        ) : (
          <List plain label={t('sessions.apps')}>
            {apps.map((app) => (
              <Item
                key={app.id}
                icon={MonitorSmartphoneIcon}
                title={app.name}
                description={app.lastUsedAt ? t('sessions.appUsed', { date: format.dateTime(app.lastUsedAt), ip: app.lastIp ?? '' }) : t('sessions.appNever')}
                actions={
                  <Button variant="text" compact onClick={() => router.delete(`/account/apps/${app.id}`, { preserveScroll: true })}>
                    {t('sessions.end')}
                  </Button>
                }
              />
            ))}
          </List>
        )}
      </Card>
    </AccountPage>
  )
}
