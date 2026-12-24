import { useFormat, useT } from '@/i18n'
import type { MailDomainView } from '@/types/api'
import { IconButton } from '@/ui/Button'
import { Switch } from '@/ui/Fields'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { StatusChip } from '@/ui/kit'
import { HOVER_ACTION, ROW_CLASS } from '@/ui/Toolbar'
import { openRow } from '@/ui/hooks/useListKeys'
import { ActionCell, ActionHead, Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/ui/Table'
import { hasKey } from './mailModel'
import { EllipsisVerticalIcon, KeyRoundIcon, ListChecksIcon, Trash2Icon } from 'lucide-react'

export type DomainAction = 'records' | 'generate' | 'rotate' | 'removeKey' | 'remove'

type Props = { domains: readonly MailDomainView[]; onEnable: (domain: MailDomainView, enabled: boolean) => void; onAction: (domain: MailDomainView, action: DomainAction) => void }

export function DomainsTable({ domains, onEnable, onAction }: Props) {
  const t = useT()
  const format = useFormat()
  const entries = (domain: MailDomainView): MenuEntry[] => [
    { id: 'records', label: t('admin.mail.showRecords'), icon: ListChecksIcon, onSelect: () => onAction(domain, 'records') },
    ...(hasKey(domain.dkimSelector)
      ? [
          { id: 'rotate', label: t('admin.mail.rotateKey'), icon: KeyRoundIcon, onSelect: () => onAction(domain, 'rotate') },
          { id: 'removeKey', label: t('admin.mail.removeKey'), icon: KeyRoundIcon, onSelect: () => onAction(domain, 'removeKey') },
        ]
      : [{ id: 'generate', label: t('admin.mail.generateKey'), icon: KeyRoundIcon, onSelect: () => onAction(domain, 'generate') }]),
    { kind: 'separator', id: 'sep' },
    { id: 'remove', label: t('admin.mail.remove'), icon: Trash2Icon, danger: true, onSelect: () => onAction(domain, 'remove') },
  ]
  return (
    <Table aria-label={t('admin.mail.title')}>
      <TableHeader>
        <TableRow>
          <TableHead>{t('admin.mail.col.domain')}</TableHead>
          <TableHead>{t('admin.mail.col.dkim')}</TableHead>
          <TableHead className="hidden md:table-cell">{t('admin.mail.col.added')}</TableHead>
          <TableHead>{t('admin.mail.col.enabled')}</TableHead>
          <ActionHead />
        </TableRow>
      </TableHeader>
      <TableBody>
        {domains.map((domain) => (
          <TableRow key={domain.id} data-row tabIndex={-1} className={ROW_CLASS} onClick={(event) => openRow(event, () => onAction(domain, 'records'))}>
            <TableCell className="text-base">{domain.name}</TableCell>
            <TableCell>{hasKey(domain.dkimSelector) ? <StatusChip label={t('admin.mail.keyReady', { selector: domain.dkimSelector })} signal="green" /> : <StatusChip label={t('admin.mail.noKey')} signal="amber" />}</TableCell>
            <TableCell className="hidden text-muted-foreground md:table-cell">{format.date(domain.createdAt)}</TableCell>
            <TableCell>
              <Switch checked={domain.isEnabled} label={t('admin.mail.enable', { name: domain.name })} onChange={(checked) => onEnable(domain, checked)} />
            </TableCell>
            <ActionCell className="w-12 text-right">
              <div className={HOVER_ACTION}>
                <Menu align="end" trigger={<IconButton icon={EllipsisVerticalIcon} label={t('admin.mail.actions', { name: domain.name })} />} entries={entries(domain)} />
              </div>
            </ActionCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  )
}
