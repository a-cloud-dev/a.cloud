import { whenConfirmed } from '@/http/confirmation'
import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { AdminSessionView, UserFactorsView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { Item, List } from '@/ui/List'
import { Properties, Property, StatusChip, Tag } from '@/ui/kit'
import { LogOutIcon, ShieldOffIcon } from 'lucide-react'

const keep = { preserveScroll: true, preserveState: true, only: ['detail'] }

export function FactorsCard({ id, name, factors }: { id: number; name: string; factors: UserFactorsView }) {
  const t = useT()
  const [confirming, setConfirming] = useState(false)
  const any = factors.totp || factors.passkeys > 0
  return (
    <Card title={t('admin.user.security')} description={t('admin.user.securityLead')}>
      <Properties label={t('admin.user.security')}>
        <Property label={t('admin.user.totp')}>
          <StatusChip label={factors.totp ? t('admin.user.totpOn') : t('admin.user.totpOff')} signal={factors.totp ? 'green' : 'gray'} />
        </Property>
        <Property label={t('admin.user.passkeys')}>{t('admin.user.passkeyCount', { n: factors.passkeys })}</Property>
        <Property label={t('admin.user.recovery')}>{t('admin.user.recoveryLeft', { n: factors.recoveryRemaining })}</Property>
      </Properties>
      {confirming ? (
        <InlineConfirm
          title={t('admin.user.resetFactorsTitle', { name })}
          description={t('admin.user.resetFactorsBody')}
          confirmLabel={t('admin.user.resetFactors')}
          onCancel={() => setConfirming(false)}
          onConfirm={() => {
            whenConfirmed((onError) => router.delete(`/admin/users/${id}/second-factor`, { ...keep, onError }))
            setConfirming(false)
          }}
        />
      ) : null}
      <div>
        <Button variant="outlined" icon={ShieldOffIcon} disabled={!any} onClick={() => setConfirming(true)}>
          {t('admin.user.resetFactors')}
        </Button>
      </div>
    </Card>
  )
}

export function SessionsCard({ id, name, sessions }: { id: number; name: string; sessions: AdminSessionView[] }) {
  const t = useT()
  const format = useFormat()
  const [confirming, setConfirming] = useState(false)
  return (
    <Card
      title={t('admin.user.sessions')}
      description={t('admin.user.sessionsLead')}
      actions={
        sessions.length > 0 ? (
          <Button variant="outlined" compact icon={LogOutIcon} onClick={() => setConfirming(true)}>
            {t('admin.user.endAll')}
          </Button>
        ) : undefined
      }
    >
      {confirming ? (
        <InlineConfirm
          title={t('admin.user.endAllTitle', { name })}
          description={t('admin.user.endAllBody')}
          confirmLabel={t('admin.user.endAll')}
          onCancel={() => setConfirming(false)}
          onConfirm={() => {
            router.delete(`/admin/users/${id}/sessions`, keep)
            setConfirming(false)
          }}
        />
      ) : null}
      {sessions.length === 0 ? (
        <p className="text-sm text-muted-foreground">{t('admin.user.noSessions')}</p>
      ) : (
        <List plain label={t('admin.user.sessions')}>
          {sessions.map((session) => (
            <Item
              key={session.id}
              title={session.device || session.ip}
              description={`${session.ip} · ${t('admin.user.lastSeen', { date: format.date(session.lastSeenAt) })}`}
              trailing={session.isSso ? <Tag>{t('admin.user.sso')}</Tag> : undefined}
              actions={
                <Button variant="quiet" compact onClick={() => router.delete(`/admin/users/${id}/sessions/${session.id}`, keep)}>
                  {t('admin.user.endSession')}
                </Button>
              }
            />
          ))}
        </List>
      )}
    </Card>
  )
}
