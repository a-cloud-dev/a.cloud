import { use, useRef, useState } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import type { Json } from '@a-cloud/ui/protocol'
import { useT } from '@/i18n'
import { getBytes } from '@/http/bytes'
import { liveRooms } from '@/http/liveRooms'
import { uploadForPlugin } from '@/http/pluginCall'
import { Button } from '@/ui/Button'
import { Empty } from '@/ui/Empty'
import { globalKeys, runGlobalKey } from '@/ui/hooks/hotkeys'
import { watchFrameWriting, type FrameWriting } from '@/ui/hooks/frameWriting'
import { surfaceTheme, watchSurfaceTheme } from '@/ui/hooks/surfaceEnvironment'
import { useSurfaceLink } from '@/ui/hooks/useSurfaceLink'
import { SurfaceFrame } from '@/ui/SurfaceFrame'
import { surfaceFonts } from '../surface/fonts.ts'
import { surfaceRooms } from '../surface/rooms.ts'
import { openSurface, type SurfaceHandlers, type SurfaceHost } from '../surface/host.ts'
import { Filled } from './named.ts'
import { surfaceReach } from './surfaceReach.ts'
import { fileAddress, type Session } from './session.ts'

type Props = { session: Session; id: number; props: PropsOf<'Surface'> }

const current = (session: Session, id: number) => {
  const node = session.node(id)
  return node?.type === 'Surface' ? node.props : undefined
}

type Wiring = {
  session: Session
  id: number
  fail: (reason: string) => void
  started: number
  rooms: ReturnType<typeof surfaceRooms>
  reach: ReturnType<typeof surfaceReach>
  writing: FrameWriting
  painted: () => void
}

function fileOf(session: Session, id: number, name: string): string {
  const files = current(session, id)?.files ?? {}
  const url = Object.hasOwn(files, name) ? fileAddress(session.pageFiles(), files[name]) : undefined
  if (url === undefined) throw new Error(`the element names no file ${name}`)
  return url
}

function handlers({ session, id, fail, started, rooms, reach, writing, painted }: Wiring): SurfaceHandlers {
  return {
    open: reach.open,
    download: reach.download,
    live: rooms.act,
    send: (type: string, data: Json) => {
      if (session.node(id)?.events.includes('message')) session.emit(id, 'message', { type, data })
    },
    shortcut: runGlobalKey,
    writing: writing.wrote,
    left: writing.left,
    read: async (name) => new Uint8Array(await getBytes(fileOf(session, id, name))).buffer,
    fontList: async () => (await import('../surface/sharedFonts.ts')).sharedFontList(),
    font: async (wanted) => (await import('../surface/sharedFonts.ts')).sharedFont(wanted),
    upload: (name, blob) => uploadForPlugin(session.plugin.id, new File([blob], name, { type: blob.type }), () => undefined),
    painted: () => {
      painted()
      performance.measure(`surface:${current(session, id)?.name}`, { start: started })
      if (current(session, id)?.autoFocus) reach.offer()
    },
    fail,
  }
}

function LiveSurface({ session, id, props, fail }: Props & { fail: (reason: string) => void }) {
  const host = useRef<SurfaceHost | null>(null)
  const shown = useRef<HTMLIFrameElement | null>(null)
  const release = useRef<(() => void)[]>([])
  const [started] = useState(() => performance.now())
  const [ready, setReady] = useState(false)
  const t = useT()
  const names = Object.keys(props.files ?? {}).join('\n')
  const filled = use(Filled)

  const open = (frame: Window, element: HTMLIFrameElement) => {
    shown.current = element
    const reach = surfaceReach({ frame: () => shown.current, focused: () => host.current?.focus(), fileUrl: (name) => fileOf(session, id, name) })
    const closed = new AbortController()
    release.current.push(() => closed.abort())
    void surfaceFonts().then((fonts) => {
      if (closed.signal.aborted) return
      const data = current(session, id)?.data ?? null
      const files = Object.keys(current(session, id)?.files ?? {})
      const rooms = surfaceRooms(liveRooms, session.plugin.id, `${session.plugin.digest}.${session.plugin.assets ?? ''}`)
      const writing = watchFrameWriting(session, element)
      release.current.push(rooms.leaveAll, writing.stop)
      const opened = openSurface(frame, { data, files, fonts, theme: surfaceTheme(), shortcuts: globalKeys() }, handlers({ session, id, fail, started, rooms, reach, writing, painted: () => setReady(true) }))
      host.current = opened
      release.current.push(session.surface(id, opened.message, reach.focus), watchSurfaceTheme(opened.theme), opened.close)
    })
  }

  useSurfaceLink(
    props.data,
    names,
    () => host.current?.data(props.data ?? null),
    () => host.current?.files(names === '' ? [] : names.split('\n')),
    () => release.current.splice(0).forEach((stop) => stop()),
  )

  return (
    <SurfaceFrame
      src={`/plugin-surface/${session.plugin.id}/${session.plugin.assets}/${props.name}`}
      title={props.label}
      loading={t('common.loading')}
      ready={ready}
      height={props.height === 'fill' ? undefined : props.height}
      fill={filled && (props.height === undefined || props.height === 'fill')}
      onOpen={open}
      onLeave={() => fail('the surface left its page')}
    />
  )
}

export function RemoteSurface({ session, id, props }: Props) {
  const t = useT()
  const [attempt, setAttempt] = useState(0)
  const [failed, setFailed] = useState(false)
  const declared = session.plugin.assets && Object.hasOwn(session.plugin.surfaces ?? {}, props.name)

  if (failed || !declared) {
    const retry = () => {
      setFailed(false)
      setAttempt(attempt + 1)
    }
    return (
      <Empty
        role="alert"
        title={t('plugin.failed.title')}
        body={t('plugin.failed.body', { name: session.plugin.name })}
        action={declared ? <Button variant="filled" onClick={retry}>{t('plugin.reload')}</Button> : undefined}
      />
    )
  }
  return (
    <LiveSurface
      key={`${attempt}:${props.name}`}
      session={session}
      id={id}
      props={props}
      fail={(reason) => {
        console.warn(`plugin ${session.plugin.id}: ${reason}`)
        setFailed(true)
      }}
    />
  )
}
