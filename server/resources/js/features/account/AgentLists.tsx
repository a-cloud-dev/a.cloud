import { router } from '@inertiajs/react'
import type { AgentCallView, AgentTokenView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Item, List } from '@/ui/List'
import { StatusChip } from '@/ui/kit'
import { Table, TableBody, TableCell, TableRow } from '@/ui/Table'
import { KeyRoundIcon } from 'lucide-react'

export function AgentLists({ tokens, calls }: { tokens: AgentTokenView[]; calls: AgentCallView[] }) {
  const t = useT()
  const format = useFormat()
  return (
    <>
      <Card title={t('account.agents.tokens')} description={t('account.agents.tokensBody')}>
        {tokens.length === 0 ? (
          <p className="text-sm text-muted-foreground">{t('account.agents.none')}</p>
        ) : (
          <List plain label={t('account.agents.tokens')}>
            {tokens.map((token) => (
              <Item
                key={token.id}
                icon={KeyRoundIcon}
                title={token.name}
                description={`${token.scopes.join(', ')} · ${[...token.folders.map((folder) => folder.name), ...token.apps.map((app) => t(app.mayWrite ? 'account.agents.appChanges' : 'account.agents.appReads', { name: app.name }))].join(', ')} · ${t('account.agents.expires')} ${format.date(token.expiresAt)}`}
                trailing={token.revokedAt === null ? undefined : <StatusChip label={t('account.agents.revoked')} />}
                actions={
                  token.revokedAt === null ? (
                    <Button variant="text" compact onClick={() => router.delete(`/account/agents/${token.id}`, { preserveScroll: true })}>
                      {t('account.agents.revoke', { name: token.name })}
                    </Button>
                  ) : undefined
                }
              />
            ))}
          </List>
        )}
      </Card>
      <Card title={t('account.agents.calls')} description={t('account.agents.callsBody')}>
        {calls.length === 0 ? (
          <p className="text-sm text-muted-foreground">{t('account.agents.noCalls')}</p>
        ) : (
          <Table aria-label={t('account.agents.calls')}>
            <TableBody>
              {calls.map((call) => (
                <TableRow key={call.id}>
                  <TableCell className="text-muted-foreground">{format.dateTime(call.createdAt)}</TableCell>
                  <TableCell>{call.agentName}</TableCell>
                  <TableCell className="whitespace-normal">{call.summary || call.tool}</TableCell>
                  <TableCell>
                    <StatusChip label={call.outcome} />
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
      </Card>
    </>
  )
}
