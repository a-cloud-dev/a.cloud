import type { AuditEventView } from '@/types/api'
import { useFormat, useT } from '@/i18n'
import { Drawer } from '@/ui/Drawer'
import { Properties, Property, StatusChip } from '@/ui/kit'
import { actionText, actorText, outcomeText, sentenceOf, signalOf } from './model'

export function AuditDetail({ entry, onClose }: { entry: AuditEventView | null; onClose: () => void }) {
  const t = useT()
  const format = useFormat()
  const more = entry ? Object.entries(entry.details) : []
  return (
    <Drawer open={entry !== null} onClose={onClose} side="right" title={t('audit.detail')} className="w-120 gap-3 p-4">
      <h2 className="text-base font-semibold">{t('audit.detail')}</h2>
      {entry ? (
        <>
          <p className="text-base">{sentenceOf(t, entry)}</p>
          <Properties label={t('audit.detail')}>
            <Property label={t('audit.field.time')}>{format.dateTime(entry.at)}</Property>
            <Property label={t('audit.field.person')}>{actorText(t, entry)}</Property>
            <Property label={t('audit.field.event')}>{actionText(t, entry.action)}</Property>
            <Property label={t('audit.field.object')}>{entry.objectLabel || entry.objectType || '–'}</Property>
            <Property label={t('audit.field.result')}>
              <StatusChip label={outcomeText(t, entry.outcome)} signal={signalOf(entry.outcome)} />
            </Property>
            <Property label={t('audit.field.address')}>{entry.ip}</Property>
            <Property label={t('audit.field.device')}>
              <span className="break-all text-muted-foreground">{entry.userAgent || '–'}</span>
            </Property>
          </Properties>
          {more.length > 0 ? (
            <section aria-label={t('audit.field.more')} className="grid gap-1">
              <h3 className="text-sm font-medium text-muted-foreground">{t('audit.field.more')}</h3>
              <Properties label={t('audit.field.more')}>
                {more.map(([key, value]) => (
                  <Property key={key} label={key === 'with' ? t('audit.field.with') : key}>
                    <span className="break-all">{key === 'with' && value === 'public link' ? t('audit.publicLink') : value}</span>
                  </Property>
                ))}
              </Properties>
            </section>
          ) : null}
        </>
      ) : null}
    </Drawer>
  )
}
