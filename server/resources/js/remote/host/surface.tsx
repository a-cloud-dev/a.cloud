import { use, useEffect, useRef, useState } from 'react'
import type { Json } from '@a-cloud/ui/protocol'
import { useT } from '@/i18n'
import { getBytes, statusOf } from '@/http/bytes'
import { liveRooms } from '@/http/liveRooms'
import { uploadForPlugin } from '@/http/pluginCall'
import { Button } from '@/ui/Button'
import { Empty } from '@/ui/Empty'
import { beforeUnload } from '@/ui/dom/beforeUnload'
import { whenStayed } from '@/ui/dom/stayed'
import { shownAddress } from '@/ui/dom/openTab'
import { reloadPage } from '@/ui/dom/reloadPage'
import { coreKeys, globalKeys } from '@/ui/hotkeys'
import { scrolledInFrame } from '@/ui/useScrollAway'
import { watchFrameWriting, type FrameWriting } from '@/ui/dom/frameWriting'
import { surfaceTheme, watchSurfaceTheme } from '@/ui/dom/surfaceEnvironment'
import { useWhileMounted } from '@/ui/hooks/useWhileMounted'
import { watchFootRoom } from '@/ui/footRoom'
import { SurfaceFrame } from '@/ui/SurfaceFrame'
import { surfaceFonts } from '../surface/fonts.ts'
import { surfaceRooms } from '../surface/rooms.ts'
import { openSurface, type SurfaceHandlers, type SurfaceHost } from '../surface/host.ts'
import { Filled } from './named.ts'
import { Owner } from './owner.ts'
import { holdsWork } from './renewal.ts'
import { openOwn } from './linkOf.ts'
import { surfaceHeld } from './surfaceHeld.ts'
import { surfaceStore } from './surfaceStore.ts'
import { awaitAnswer } from './surfaceAnswer.ts'
import { stoodBefore, stands } from './surfaceStanding.ts'
import { useCopy } from './useCopy.ts'
import { useBegin } from './useBegin.ts'
import { surfaceKeys } from './surfaceKeys.ts'
import { surfacePreview } from './surfacePreview.ts'
import { surfaceReach } from './surfaceReach.ts'
import { useSurfaceAsking, type Ask } from './surfaceAsk.tsx'
import type { PartProps } from './part.ts'
import { linkOf } from './linkOf.ts'
import { fileAddress, type Session } from './session.ts'

type Props = PartProps<'Surface'>

const current = (session: Session, id: number) => {
  const node = session.node(id)
  return node?.type === 'Surface' ? node.props : undefined
}

type Wiring = {
  session: Session
  id: number
  fail: (reason: string) => void
  started: number
  held: ReturnType<typeof surfaceHeld>
  reach: ReturnType<typeof surfaceReach>
  ask: Ask
  writing: FrameWriting
  answered: () => void
  painted: () => void
  height: (pixels: number) => void
}

function fileOf(session: Session, id: number, name: string): string {
  const files = current(session, id)?.files ?? {}
  const url = Object.hasOwn(files, name) ? fileAddress(session.pageFiles(), files[name]) : undefined
  if (url === undefined) throw new Error(`the element names no file ${name}`)
  return url
}

function handlers({ session, id, fail, started, held, reach, ask, writing, answered, painted, height }: Wiring): SurfaceHandlers {
  return {
    ask: (asked) => ask(asked, reach),
    open: reach.open,
    download: reach.download,
    live: held.live,
    store: held.store,
    send: (type: string, data: Json) => {
      if (session.node(id)?.events.includes('message')) session.emit(id, 'message', { type, data })
    },
    ...surfaceKeys(session, reach.isFocused),
    writing: () => {
      writing.wrote()
      session.begun.look()
    },
    left: writing.left,
    stood: (places) => stands(session, current(session, id)?.name, places),
    scrolled: scrolledInFrame,
    height,
    started: answered,
    read: async (name) => new Uint8Array(await getBytes(fileOf(session, id, name))).buffer,
    preview: async (name, size) => surfacePreview(fileOf(session, id, name), size),
    fontList: async () => (await import('../surface/sharedFonts.ts')).sharedFontList(),
    font: async (wanted) => (await import('../surface/sharedFonts.ts')).sharedFont(wanted),
    upload: async (name, blob) => session.begun.mayWrite() ? uploadForPlugin(session.plugin.id, new File([blob], name, { type: blob.type }), () => undefined) : Promise.reject(new Error('nothing is sent before the person does something in the form')),
    painted: () => {
      painted()
      performance.measure(`surface:${current(session, id)?.name}`, { start: started })
      if (current(session, id)?.autoFocus) reach.offer()
    },
    fail,
  }
}

const UNMEASURED = 80
const LEAST = 20
const MOST = 4000

function heightOf({ height, most = MOST }: Props['node']['props'], measured: number): number | undefined {
  if (height !== 'content') return height === 'fill' ? undefined : height
  return Math.max(LEAST, Math.min(measured, most))
}

type Ends = { fail: (reason: string) => void; signedOut: () => void; gone: () => void }

function LiveSurface({ session, node: { id, props }, fail, signedOut, gone }: Props & Ends) {
  const host = useRef<SurfaceHost | null>(null)
  const shown = useRef<HTMLIFrameElement | null>(null)
  const release = useRef<(() => void)[]>([])
  const [started] = useState(() => performance.now())
  const person = use(Owner)
  const [ready, setReady] = useState(false)
  const [measured, setMeasured] = useState(UNMEASURED)
  const fits = props.height === 'content'
  const names = Object.keys(props.files ?? {}).join('\n')
  const filled = use(Filled)
  const asking = useSurfaceAsking(shown, session.plugin.name, { copy: useCopy(session), link: (to) => linkOf(session, to), beginning: useBegin(session) })
  const address = `/plugin-surface/${session.plugin.id}/${session.plugin.assets}/${props.name}`

  const open = (frame: Window, element: HTMLIFrameElement) => {
    shown.current = element
    const reach = surfaceReach({ frame: () => shown.current, focused: () => host.current?.focus(), fileUrl: (name) => fileOf(session, id, name), open: (address) => openOwn(session, address) })
    const closed = new AbortController()
    release.current.push(() => closed.abort())
    void surfaceFonts().then((fonts) => {
      if (closed.signal.aborted) return
      const data = current(session, id)?.data ?? null
      const files = Object.keys(current(session, id)?.files ?? {})
      const rooms = surfaceRooms(liveRooms, session.plugin.id, `${session.plugin.digest}.${session.plugin.assets ?? ''}`)
      const store = surfaceStore(person, session.plugin.id)
      const held = surfaceHeld(session, rooms, store)
      const writing = watchFrameWriting(session, element)
      release.current.push(held.leave, rooms.leaveAll, store.close, writing.stop)
      const answered = awaitAnswer(() => statusOf(address), { signedOut, gone, fail })
      release.current.push(answered)
      const opened = openSurface(frame, { data, files, fonts, theme: surfaceTheme(), shortcuts: globalKeys(), coreKeys: coreKeys(), fits, stood: stoodBefore(session, props.name) }, handlers({ session, id, fail, started, held, reach, ask: asking.ask, writing, answered, painted: () => setReady(true), height: setMeasured }))
      host.current = opened
      const deliver = (type: string, data: Json, isPressed: boolean) => {
        if (isPressed) asking.allow()
        opened.message(type, data)
      }
      release.current.push(session.surface(id, deliver, reach.focus), watchSurfaceTheme(opened.theme), ...(props.height === 'fill' ? [watchFootRoom(element, opened.foot)] : []), whenStayed(opened.stayed), opened.close)
    })
  }

  useEffect(() => host.current?.data(props.data ?? null), [props.data])
  useEffect(() => host.current?.files(names === '' ? [] : names.split('\n')), [names])
  useEffect(() => {
    const stops = release.current
    return () => stops.splice(0).forEach((stop) => stop())
  }, [])

  return (
    <>
      <SurfaceFrame
        src={address}
        title={props.label}
        ready={ready}
        height={heightOf(props, measured)}
        fill={filled && (props.height === undefined || props.height === 'fill')}
        onOpen={open}
        onLeave={() => fail('the surface left its page')}
      />
      {asking.shown}
    </>
  )
}

type Trouble = 'failed' | 'signedOut' | 'older'

function Older({ session }: { session: Session }) {
  const t = useT()
  useWhileMounted(() => beforeUnload(() => holdsWork(session)))
  return <Empty role="alert" title={t('plugin.older.title')} body={t('plugin.older.body')} action={<Button variant="filled" onClick={reloadPage}>{t('plugin.older.reload')}</Button>} />
}

function Stopped({ trouble, name, retry }: { trouble: Exclude<Trouble, 'older'>; name: string; retry?: () => void }) {
  const t = useT()
  const again = retry ? <Button variant={trouble === 'failed' ? 'filled' : 'outlined'} onClick={retry}>{t('plugin.reload')}</Button> : undefined
  if (trouble === 'failed') return <Empty role="alert" title={t('plugin.failed.title')} body={t('plugin.failed.body', { name })} action={again} />
  const signIn = <Button variant="filled" href={shownAddress()} target="_blank">{t('auth.login.submit')}</Button>
  return <Empty role="alert" title={t('plugin.signedOut.title')} body={t('plugin.signedOut.body')} action={<>{signIn}{again}</>} />
}

export function RemoteSurface({ session, node }: Props) {
  const { props } = node
  const [attempt, setAttempt] = useState(0)
  const [trouble, setTrouble] = useState<Trouble | null>(null)
  const declared = session.plugin.assets && Object.hasOwn(session.plugin.surfaces ?? {}, props.name)

  if (trouble === 'older') return <Older session={session} />
  if (trouble !== null || !declared) {
    const retry = () => {
      setTrouble(null)
      setAttempt(attempt + 1)
    }
    return <Stopped trouble={trouble ?? 'failed'} name={session.plugin.name} retry={declared ? retry : undefined} />
  }
  return (
    <LiveSurface
      key={`${attempt}:${props.name}:${props.height === 'content'}`}
      session={session}
      node={node}
      gone={() => setTrouble('older')}
      signedOut={() => setTrouble('signedOut')}
      fail={(reason) => {
        console.warn(`plugin ${session.plugin.id}: ${reason}`)
        setTrouble('failed')
      }}
    />
  )
}
