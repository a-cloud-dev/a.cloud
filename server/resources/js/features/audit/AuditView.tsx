import { useState } from 'react'
import { router, usePage } from '@inertiajs/react'
import type { AuditEventView, AuditPage, AuditSettings } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Empty } from '@/ui/Empty'
import { TextField } from '@/ui/Fields'
import { Page } from '@/ui/Page'
import { ROW_CLASS } from '@/ui/Toolbar'
import { useListKeys } from '@/ui/hooks/useListKeys'
import { StatusChip } from '@/ui/kit'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/ui/Table'
import { AuditDetail } from './AuditDetail'
import { AuditToolbar } from './AuditToolbar'
import { filtersOf, outcomeText, queryOf, sentenceOf, signalOf, type Filters } from './model'

type Props = { page: AuditPage; settings: AuditSettings }

const COLUMNS = ['audit.time', 'audit.event', 'audit.address', 'audit.result'] as const

function Row({ entry, onOpen }: { entry: AuditEventView; onOpen: () => void }) {
  const t = useT()
  const format = useFormat()
  return (
    <TableRow data-row tabIndex={-1} className={ROW_CLASS} onClick={onOpen}>
      <TableCell className="hidden text-muted-foreground md:table-cell">{format.dateTime(entry.at)}</TableCell>
      <TableCell className="whitespace-normal">
        <span className="block">{sentenceOf(t, entry)}</span>
        <span className="block text-sm text-muted-foreground md:hidden">{format.dateTime(entry.at)}</span>
      </TableCell>
      <TableCell className="hidden text-muted-foreground md:table-cell">{entry.ip}</TableCell>
      <TableCell>
        <StatusChip label={outcomeText(t, entry.outcome)} signal={signalOf(entry.outcome)} />
      </TableCell>
    </TableRow>
  )
}

export function AuditView({ page, settings }: Props) {
  const t = useT()
  const url = usePage().url
  const [selected, setSelected] = useState<AuditEventView | null>(null)
  useListKeys('input[name=q]')
  const filters = filtersOf(url)
  const last = page.events[page.events.length - 1]
  const visit = (next: Filters, before?: number) => router.get('/admin/audit', queryOf(next, before), { preserveState: true, replace: before === undefined, only: ['page'] })
  return (
    <Page title={t('audit.title')} lead={t('audit.lead')}>
      <AuditToolbar key={url} filters={filters} onChange={(change) => visit({ ...filters, ...change })} />
      {page.events.length === 0 ? (
        <Empty layout="note" title={t('audit.none')} />
      ) : (
        <Card flush>
          <Table aria-label={t('audit.title')}>
            <TableHeader>
              <TableRow>
                {COLUMNS.map((key) => (
                  <TableHead key={key} className={key === 'audit.address' || key === 'audit.time' ? 'hidden md:table-cell' : undefined}>
                    {t(key)}
                  </TableHead>
                ))}
              </TableRow>
            </TableHeader>
            <TableBody>
              {page.events.map((entry) => (
                <Row key={entry.id} entry={entry} onOpen={() => setSelected(entry)} />
              ))}
            </TableBody>
          </Table>
        </Card>
      )}
      {page.hasMore && last ? (
        <div className="mt-3">
          <Button variant="outlined" onClick={() => visit(filters, last.id)}>
            {t('audit.older')}
          </Button>
        </div>
      ) : null}
      <Card title={t('audit.retentionTitle')} description={t('audit.retentionBody')} className="mt-6 max-w-140">
        <TextField
          label={t('audit.retentionDays')}
          type="number"
          defaultValue={settings.retentionDays}
          onBlur={(event) => router.put('/admin/audit/settings', { retentionDays: Number(event.target.value) }, { preserveScroll: true })}
        />
      </Card>
      <AuditDetail entry={selected} onClose={() => setSelected(null)} />
    </Page>
  )
}
