import { useReducer, useRef } from 'react'
import { Button } from '@/ui/Button'
import { FilePicker } from '@/ui/FilePicker'
import { download } from '@/ui/hooks/download'
import { notify, notifyError } from '@/ui/hooks/snackbar'
import { calendarsApi } from '../data/calendars'
import { Dot } from '@/ui/kit/Dot'
import { lazyView } from '@/ui/lazyView'
import { SideList, type SideEntry } from '@/ui/SideList'
import { useEnv } from '../state/env'
import type { CalendarInfo } from '../engine/model'
import { calendarLabel, calendarNameKey } from './calendarNames'
import { CalendarManager, type ManageTarget } from './CalendarManager'
import { MiniMonth } from './MiniMonth'
import { signalFor } from './palette'
import { DownloadIcon, PencilIcon, RefreshCwIcon, RssIcon, Trash2Icon, UploadIcon, UserPlusIcon, UsersIcon } from 'lucide-react'

const CalendarShareDialog = lazyView(() => import('./CalendarShareDialog').then((module) => module.CalendarShareDialog), null)

type Props = {
  calendars: readonly CalendarInfo[]
  anchorDay: number
  today: number
  findTimeOpen: boolean
  canFindTime: boolean
  onFindTime: () => void
  onPick: (day: number) => void
  onMonth: (day: number) => void
  onToggle: (id: string, visible: boolean) => void
}

type Manage = { target: ManageTarget | null; sharing: CalendarInfo | null }
const mergeManage = (state: Manage, change: Partial<Manage>): Manage => ({ ...state, ...change })

export function Sidebar(props: Props) {
  const env = useEnv()
  const { t, locale } = env
  const picker = useRef<HTMLInputElement>(null)
  const importInto = useRef<string | null>(null)
  const [manage, patchManage] = useReducer(mergeManage, { target: null, sharing: null })
  const mine = props.calendars.filter((calendar) => calendar.kind === 'personal' || calendar.kind === 'team')
  const others = props.calendars.filter((calendar) => !mine.includes(calendar))
  const label = (calendar: CalendarInfo) => {
    const key = calendarNameKey(calendar.id)
    return key && locale === 'en' ? t(key) : calendarLabel(calendar, t)
  }
  const refresh = (calendar: CalendarInfo) =>
    calendarsApi.refresh(calendar.id).then(
      (view) => {
        env.store.dropCalendar(calendar.id)
        env.reloadEvents(calendar.id)
        calendarsApi.list().then((listed) => env.store.setCalendars(listed))
        notify(view.subscription?.error ? view.subscription.error : t('cal.subscribe.refreshed', { name: calendar.name }))
      },
      () => notifyError(t('cal.toast.failed')),
    )
  const importFile = (file: File) => {
    const id = importInto.current
    if (!id) return
    file.text().then((text) => calendarsApi.importFile(id, text)).then(
      (done) => {
        env.reloadEvents(id)
        notify(t('cal.import.done', { added: done.added, updated: done.updated, skipped: done.skipped }))
      },
      () => notifyError(t('cal.import.failed')),
    )
  }
  const menuOf = (calendar: CalendarInfo) => {
    if (calendar.virtual) return undefined
    const feed = calendar.subscription != null
    const owned = calendar.rights.mayAdmin
    return [
      ...(feed && owned ? [{ id: 'refresh', label: t('cal.subscribe.refresh'), icon: RefreshCwIcon, onSelect: () => void refresh(calendar) }] : []),
      ...(!feed && calendar.rights.mayWriteAll
        ? [{ id: 'import', label: t('cal.import'), icon: UploadIcon, onSelect: () => {
            importInto.current = calendar.id
            picker.current?.click()
          } }]
        : []),
      ...(calendar.rights.mayReadItems ? [{ id: 'export', label: t('cal.export'), icon: DownloadIcon, onSelect: () => download(calendarsApi.exportUrl(calendar.id)) }] : []),
      ...(owned
        ? [
            { id: 'share', label: t('cal.share'), icon: UserPlusIcon, onSelect: () => patchManage({ sharing: calendar }) },
            { id: 'edit', label: t('cal.manage.edit'), icon: PencilIcon, onSelect: () => patchManage({ target: { kind: 'edit' as const, calendar } }) },
            { id: 'delete', label: t('cal.delete'), icon: Trash2Icon, danger: true, onSelect: () => patchManage({ target: { kind: 'delete' as const, calendar } }) },
          ]
        : []),
    ]
  }
  const entries = (items: readonly CalendarInfo[]): SideEntry[] =>
    items.map((calendar) => ({
      id: calendar.id,
      label: label(calendar),
      icon: calendar.subscription ? <RssIcon className={calendar.subscription.error ? 'size-4 text-destructive' : 'size-4'} aria-label={calendar.subscription.error ?? t('cal.subscribe.badge')} /> : <Dot signal={signalFor(calendar.color)} />,
      check: { checked: calendar.isVisible, onChange: (visible) => props.onToggle(calendar.id, visible) },
      menuLabel: t('cal.manage.more', { name: calendar.name }),
      menu: menuOf(calendar),
    }))
  return (
    <div className="flex flex-col gap-1">
      <MiniMonth anchorDay={props.anchorDay} today={props.today} onPick={props.onPick} onMonth={props.onMonth} />
      {props.canFindTime ? (
        <Button variant={props.findTimeOpen ? 'tonal' : 'text'} icon={UsersIcon} block align="start" aria-pressed={props.findTimeOpen} onClick={props.onFindTime}>
          {t('cal.searchPeople')}
        </Button>
      ) : null}
      <SideList title={t('cal.myCalendars')} items={entries(mine)} add={{ label: t('cal.manage.create'), onClick: () => patchManage({ target: { kind: 'create' } }) }} collapsible />
      {others.length > 0 ? <SideList title={t('cal.otherCalendars')} items={entries(others)} collapsible /> : null}
      <FilePicker ref={picker} accept=".ics,text/calendar" onFiles={(files) => files[0] && importFile(files[0])} />
      {manage.sharing ? <CalendarShareDialog calendar={manage.sharing} onClose={() => patchManage({ sharing: null })} /> : null}
      {manage.target ? <CalendarManager target={manage.target} onClose={() => patchManage({ target: null })} /> : null}
    </div>
  )
}
