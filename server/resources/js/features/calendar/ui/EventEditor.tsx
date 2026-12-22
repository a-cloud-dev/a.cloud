import { AddMeet } from '@/features/meet/light'
import { useTargetPeople } from '@/http/resources'
import { Button, IconButton } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { Switch } from '@/ui/Fields'
import { Menu } from '@/ui/Menu'
import { PersonPicker } from '@/ui/PersonPicker'
import { DateField, InlineInput, Properties, Property, Select, TimeField } from '@/ui/kit'
import { Dot } from '@/ui/kit/Dot'
import { formatTimeText, parseTimeText } from '@/ui/kit/dateText'
import { useEnv } from '../state/env'
import type { EditorDraft, RepeatChoice } from '../state/editorDraft'
import type { CalendarInfo } from '../engine/model'
import { calendarLabel } from './calendarNames'
import { CALENDAR_COLORS, signalFor } from './palette'
import { ChevronDownIcon, PlusIcon, XIcon } from 'lucide-react'

type Props = {
  draft: EditorDraft
  calendars: readonly CalendarInfo[]
  editing: boolean
  repeatLocked: boolean
  onChange: (draft: EditorDraft) => void
  onSave: () => void
  onClose: () => void
}

const TIME_BOX = 'w-24'
const INPUT_BOX = 'w-full [&_input]:h-7'
const ALERT_PRESETS = [0, 5, 10, 15, 30, 60, 120, 1440, 2880, 10080]
const REPEATS: readonly RepeatChoice[] = ['none', 'daily', 'weekdays', 'weekly', 'biweekly', 'monthly', 'yearly']

function alertOptions(current: number): number[] {
  return ALERT_PRESETS.includes(current) ? ALERT_PRESETS : [...ALERT_PRESETS, current].sort((a, b) => a - b)
}

function alertLabel(minutes: number, t: ReturnType<typeof useEnv>['t']): string {
  if (minutes === 0) return t('cal.notification.atStart')
  if (minutes % 10080 === 0) return t('cal.notification.weeks', { n: String(minutes / 10080) })
  if (minutes % 1440 === 0) return t('cal.notification.days', { n: String(minutes / 1440) })
  if (minutes % 60 === 0) return t('cal.notification.hours', { n: String(minutes / 60) })
  return t('cal.notification.minutes', { n: String(minutes) })
}

export function EventEditor({ draft, calendars, editing, repeatLocked, onChange, onSave, onClose }: Props) {
  const { t, locale, displayZone, myAddresses } = useEnv()
  const set = (patch: Partial<EditorDraft>) => onChange({ ...draft, ...patch })
  const writable = calendars.filter((calendar) => calendar.rights.mayWriteAll)
  const calendar = writable.find((item) => item.id === draft.calendarId)
  const start = t('cal.start')
  const end = t('cal.end')
  const title = t('cal.editor.title')
  const colorSignal = signalFor(draft.color ?? calendar?.color ?? '')
  return (
    <Dialog open onOpenChange={(open) => (open ? undefined : onClose())} title={editing ? t('cal.edit') : t('cal.details')} width={640} fullOnPhone>
      <form
        aria-label={editing ? t('cal.edit') : t('cal.details')}
        className="flex flex-col gap-4"
        onSubmit={(event) => {
          event.preventDefault()
          onSave()
        }}
      >
        <InlineInput autoFocus label={title} placeholder={title} variant="title" height={32} width="100%" value={draft.title} onChange={(event) => set({ title: event.target.value })} />
        <Properties>
          <Property label={start}>
            <div className="flex flex-wrap items-center gap-2">
              <div className="w-36">
                <DateField compact locale={locale} label={start} openLabel={start} value={draft.startDate} onChange={(date) => date && set({ startDate: date, endDate: draft.endDate < date ? date : draft.endDate })} />
              </div>
              {draft.allDay ? null : (
                <div className={TIME_BOX}>
                  <TimeField label={`${start} · ${t('cal.time')}`} value={parseTimeText(draft.startTime)} onChange={(minutes) => set({ startTime: formatTimeText(minutes) })} />
                </div>
              )}
            </div>
          </Property>
          <Property label={end}>
            <div className="flex flex-wrap items-center gap-2">
              <div className="w-36">
                <DateField compact locale={locale} label={end} openLabel={end} min={draft.startDate} value={draft.endDate} onChange={(date) => date && date >= draft.startDate && set({ endDate: date })} />
              </div>
              {draft.allDay ? null : (
                <div className={TIME_BOX}>
                  <TimeField label={`${end} · ${t('cal.time')}`} value={parseTimeText(draft.endTime)} onChange={(minutes) => set({ endTime: formatTimeText(minutes) })} />
                </div>
              )}
              {draft.allDay ? null : <span className="text-sm text-subtle max-sm:hidden">{displayZone}</span>}
            </div>
          </Property>
          <Property label={t('cal.allDay')}>
            <Switch label={t('cal.allDay')} checked={draft.allDay} onChange={(allDay) => set({ allDay })} />
          </Property>
          {repeatLocked ? null : (
            <Property label={t('cal.repeat')}>
              <Select property label={t('cal.repeat')} value={draft.repeat} options={REPEATS.map((value) => ({ value, label: t(`cal.repeat.${value}`) }))} onChange={(repeat) => set({ repeat, recurrenceRule: undefined })} />
            </Property>
          )}
          <Property label={t('cal.location')}>
            <div className="flex w-full items-center gap-2">
              <div className={`min-w-0 flex-1 ${INPUT_BOX}`}>
                <InlineInput variant="plain" width="100%" label={t('cal.location')} placeholder={t('cal.location.add')} value={draft.location} onChange={(event) => set({ location: event.target.value })} />
              </div>
              <AddMeet title={draft.title} location={draft.location} onLocation={(location) => set({ location })} />
            </div>
          </Property>
          <Property label={t('cal.calendar')}>
            <div className="flex w-full items-center gap-2">
              {editing ? (
                <span className="px-2">{calendar && calendarLabel(calendar, t)}</span>
              ) : (
                <Select
                  property
                  label={t('cal.calendar')}
                  value={draft.calendarId}
                  options={writable.map((item) => ({ value: item.id, label: calendarLabel(item, t), text: calendarLabel(item, t), icon: <Dot signal={signalFor(item.color)} /> }))}
                  onChange={(calendarId) => set({ calendarId })}
                />
              )}
              <Menu
                align="end"
                trigger={
                  <Button compact aria-label={t('cal.color')} endIcon={ChevronDownIcon}>
                    <Dot signal={colorSignal} />
                  </Button>
                }
                entries={[
                  { id: 'default', label: t('cal.color.default'), icon: <Dot signal={signalFor(calendar?.color ?? '')} />, checked: draft.color === null, onSelect: () => set({ color: null }) },
                  ...CALENDAR_COLORS.map((color) => ({ id: color.signal, label: color.signal, icon: <Dot signal={color.signal} />, checked: draft.color !== null && signalFor(draft.color) === color.signal, onSelect: () => set({ color: color.hex }) })),
                ]}
              />
            </div>
          </Property>
          <Property label={t('cal.status')}>
            <Select property label={t('cal.status')} value={draft.busy} options={[{ value: 'busy', label: t('cal.busy') }, { value: 'free', label: t('cal.free') }]} onChange={(busy) => set({ busy })} />
          </Property>
          <Property label={t('cal.visibility')}>
            <Select property label={t('cal.visibility')} value={draft.privacy} options={[{ value: 'public', label: t('cal.visibility.public') }, { value: 'private', label: t('cal.visibility.private') }, { value: 'secret', label: t('cal.visibility.secret') }]} onChange={(privacy) => set({ privacy })} />
          </Property>
          <Property label={t('cal.notification')}>
            <div className="flex w-full flex-col">
              {draft.alerts.map((minutes, index) => (
                <div key={index} className="flex items-center gap-1">
                  <Select property label={t('cal.notification')} value={String(minutes)} options={alertOptions(minutes).map((value) => ({ value: String(value), label: alertLabel(value, t) }))} onChange={(next) => set({ alerts: draft.alerts.map((current, at) => (at === index ? Number(next) : current)) })} />
                  <IconButton small icon={XIcon} label={t('cal.notification.remove')} onClick={() => set({ alerts: draft.alerts.filter((_, at) => at !== index) })} />
                </div>
              ))}
              <div>
                <Button compact icon={PlusIcon} onClick={() => set({ alerts: [...draft.alerts, 10] })}>
                  {t('cal.notification.add')}
                </Button>
              </div>
            </div>
          </Property>
          <Property label={t('cal.description')}>
            <InlineInput variant="plain" multiline width="100%" height={64} label={t('cal.description')} placeholder={t('cal.description.add')} value={draft.description} onChange={(event) => set({ description: event.target.value })} />
          </Property>
        </Properties>
        <section aria-label={t('cal.guests')} className="flex flex-col gap-2">
          <h3 className="text-xs font-medium text-muted-foreground">{t('cal.guests')}</h3>
          <PersonPicker chosen={draft.guests} onChange={(guests) => set({ guests })} useMatches={useTargetPeople} exclude={myAddresses} label={t('cal.guests.add')} placeholder={t('cal.guests.add')} removeLabel={(name) => t('cal.guests.remove', { name })} />
        </section>
        <div className="flex justify-end gap-2">
          <Button onClick={onClose}>{t('cal.cancel')}</Button>
          <Button type="submit" variant="filled">
            {t('cal.save')}
          </Button>
        </div>
      </form>
    </Dialog>
  )
}
