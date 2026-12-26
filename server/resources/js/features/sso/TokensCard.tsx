import { useState } from 'react'
import { router } from '@inertiajs/react'
import type { TokenUsageView } from '@/types/api'
import { useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { InlineConfirm } from '@/ui/InlineConfirm'
import { Item, List } from '@/ui/List'
import { notify } from '@/ui/dom/snackbar'
import { closes } from '@/ui/closes'
import { KeyRoundIcon } from 'lucide-react'

export function TokensCard({ users }: { users: TokenUsageView[] }) {
  const t = useT()
  const [target, setTarget] = useState<TokenUsageView | null>(null)
  const revoke = (user: TokenUsageView) =>
    router.delete(`/admin/security/users/${user.id}/tokens`, {
      preserveScroll: true,
      onSuccess: () => {
        setTarget(closes(target))
        notify(t('admin.security.revoked'))
      },
    })
  return (
    <Card title={t('admin.security.tokensTitle')} description={t('admin.security.tokensBody')}>
      {users.length === 0 ? (
        <p className="text-sm text-muted-foreground">{t('admin.security.tokensNone')}</p>
      ) : (
        <List plain label={t('admin.security.tokensTitle')}>
          {users.map((user) => (
            <Item
              key={user.id}
              icon={KeyRoundIcon}
              title={user.displayName}
              description={t('admin.security.tokensOf', { apps: user.appPasswords, agents: user.agentTokens })}
              actions={
                <Button variant="text" onClick={() => setTarget(user)}>
                  {t('admin.security.revoke')}
                </Button>
              }
              below={target?.id === user.id ? <InlineConfirm title={t('admin.security.revokeTitle', { name: target.displayName })} description={t('admin.security.revokeBody')} confirmLabel={t('admin.security.revoke')} cancelLabel={t('common.cancel')} onConfirm={() => revoke(target)} onCancel={() => setTarget(null)} /> : null}
            />
          ))}
        </List>
      )}
    </Card>
  )
}
