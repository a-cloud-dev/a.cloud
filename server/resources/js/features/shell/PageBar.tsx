import { useState, type ReactNode } from 'react'
import { ArrowLeftIcon, SearchIcon } from 'lucide-react'
import type { Me } from '@/types/api'
import { useT } from '@/i18n'
import { Avatar } from '@/ui/Avatar'
import { IconButton } from '@/ui/Button'
import { CountBeside } from '@/ui/NavBadge'
import { BarRow, type InRoom } from '@/ui/fileBar/BarRow'
import { createFileState, type OpenPage } from '@/ui/fileBar/state'
import { useAppBar } from '@/ui/appBar'
import type { SwitcherApp } from './AppSwitcher'
import { useBarRest } from './barRest'
import { BarSearch } from './BarSearch'
import { Brand } from './Brand'
import { InstanceMark } from './InstanceMark'
import { openSearch } from './openSearch'

type Props = { app: SwitcherApp; apps: readonly SwitcherApp[]; me: Me | null; phone: boolean; settings?: { label: string; open: () => void }; unread?: number; menu: ReactNode; search?: ReactNode; children: InRoom }

const SQUARE_SIZE = 20
const nameOf = (label: string, unread: number) => (unread > 0 ? `${label}, ${unread}` : label)
const NOTHING: OpenPage['end'] = []

export function PageBar({ me, ...props }: Props) {
  return me && props.phone ? <PhoneBar {...props} me={me} /> : <Bar {...props} me={me} rest={[]} />
}

function PhoneBar({ me, ...props }: Props & { me: Me }) {
  const { page } = useAppBar()
  const { rest, notices } = useBarRest(me, props.apps, props.settings)
  const isFull = (page?.end.length ?? 0) > 0
  return (
    <Bar {...props} me={me} rest={isFull ? rest : []}>
      {isFull ? notices : props.children}
    </Bar>
  )
}

function Bar({ app, me, phone, unread = 0, menu, search, rest, children }: Props & { rest: ReturnType<typeof useBarRest>['rest'] }) {
  const t = useT()
  const { page, passed, filled } = useAppBar()
  const [empty] = useState(() => ({ state: createFileState(), press: () => undefined }))
  const title = page?.title ?? passed
  const back = page?.back
  const { icon, spoken } = back && unread > 0 && app.uncounted ? { icon: app.uncounted, spoken: undefined } : app
  const bare = phone && (title !== null || !filled)
  return (
    <BarRow
      of="page"
      target={page ?? empty}
      start={page?.start}
      end={page?.end ?? NOTHING}
      content={title ?? ''}
      phone={phone}
      keepsMain
      lead={({ short }) => (
        <>
          {back ? <CountBeside count={unread}><IconButton icon={ArrowLeftIcon} label={nameOf(back.label, unread)} tipAlign="start" onClick={back.go} /></CountBeside> : menu}
          {back ? null : <InstanceMark />}
          {bare ? <span role="img" aria-label={spoken ?? app.label} className="inline-flex shrink-0">{icon}</span> : <Brand icon={icon} name={app.label} spoken={spoken} href={app.href} short={short} />}
        </>
      )}
      name={() =>
        title === null ? null : (
          <span data-slot="header-title" aria-hidden title={title} className="flex max-w-80 min-w-0 items-center gap-2 pl-1 text-base font-semibold">
            {page?.colour ? <Avatar name={title} color={page.colour} square size={SQUARE_SIZE} /> : null}
            <span className="truncate">{title}</span>
          </span>
        )
      }
      field={me ? <BarSearch open>{search}</BarSearch> : null}
      lens={me ? <IconButton icon={SearchIcon} label={t('shell.search')} onClick={openSearch} /> : null}
      rest={rest}
    >
      {children}
    </BarRow>
  )
}
