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
import { surfaceTheme, watchSurfaceTheme } from '@/ui/hooks/surfaceEnvironment'
import { useSurfaceLink } from '@/ui/hooks/useSurfaceLink'
import { SurfaceFrame } from '@/ui/SurfaceFrame'
import { surfaceFonts } from '../surface/fonts.ts'
import { surfaceRooms } from '../surface/rooms.ts'
import { openSurface, type SurfaceHandlers, type SurfaceHost } from '../surface/host.ts'
import { Filled } from './named.ts'
import { fileAddress, type Session } from './session.ts'

type Props = { session: Session; id: number; props: PropsOf<'Surface'> }

const current = (session: Session, id: number) => {
  const node = session.node(id)
  return node?.type === 'Surface' ? node.props : undefined
}

function handlers(session: Session, id: number, fail: (reason: string) => void, started: number, rooms: ReturnType<typeof surfaceRooms>): SurfaceHandlers {
  return {
    live: rooms.act,
    send: (type: string, data: Json) => {
      if (session.node(id)?.events.includes('message')) session.emit(id, 'message', { type, data })
    },
    shortcut: runGlobalKey,
    read: async (name) => {
      const files = current(session, id)?.files ?? {}
      const url = Object.hasOwn(files, name) ? fileAddress(session.pageFiles(), files[name]) : undefined
      if (url === undefined) throw new Error(`the element names no file ${name}`)
      return new Uint8Array(await getBytes(url)).buffer
    },
    fontList: async () => (await import('../surface/sharedFonts.ts')).sharedFontList(),
    font: async (wanted) => (await import('../surface/sharedFonts.ts')).sharedFont(wanted),
    upload: (name, blob) => uploadForPlugin(session.plugin.id, new File([blob], name, { type: blob.type }), () => undefined),
    painted: () => void performance.measure(`surface:${current(session, id)?.name}`, { start: started }),
    fail,
  }
}

function LiveSurface({ session, id, props, fail }: Props & { fail: (reason: string) => void }) {
  const host = useRef<SurfaceHost | null>(null)
  const release = useRef<(() => void)[]>([])
  const [started] = useState(() => performance.now())
  const names = Object.keys(props.files ?? {}).join('\n')
  const filled = use(Filled)

  const open = (frame: Window) => {
    const closed = new AbortController()
    release.current.push(() => closed.abort())
    void surfaceFonts().then((fonts) => {
      if (closed.signal.aborted) return
      const data = current(session, id)?.data ?? null
      const files = Object.keys(current(session, id)?.files ?? {})
      const rooms = surfaceRooms(liveRooms, session.plugin.id, `${session.plugin.digest}.${session.plugin.assets ?? ''}`)
      release.current.push(rooms.leaveAll)
      const opened = openSurface(frame, { data, files, fonts, theme: surfaceTheme(), shortcuts: globalKeys() }, handlers(session, id, fail, started, rooms))
      host.current = opened
      release.current.push(session.surface(id, opened.message), watchSurfaceTheme(opened.theme), opened.close)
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
      height={props.height}
      fill={filled && props.height === undefined}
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
