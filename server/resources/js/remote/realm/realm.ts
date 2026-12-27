import * as v from 'valibot'
import { guestMessage, MESSAGE_CHARS, TOO_LARGE, type GuestMessage, type HostMessage } from '@a-cloud/ui/protocol'
import { later } from '@/ui/timers'
import { MESSAGES_PER_SECOND, PING_EVERY_MS, READY_MS, SILENCE_MS } from '../limits.ts'

export type Realm = { post: (message: HostMessage) => void; destroy: () => void }

export type Listener = { message: (message: GuestMessage) => void; fail: (reason: string) => void }

const ASKED = /^\{"t":"(?:visit|call)","id":(\d+),"i":(\d+),/

const REALM_PATH = '/plugin-realm'

export function startRealm(bundle: Promise<Uint8Array>, listener: Listener): Realm {
  const frame = document.createElement('iframe')
  const channel = new MessageChannel()
  const stops = new Set<() => void>()
  let dead = false
  let window = { since: performance.now(), count: 0 }
  let askedAt: number | null = null
  let ready = false

  const destroy = () => {
    dead = true
    stops.forEach((stop) => stop())
    channel.port1.close()
    frame.remove()
  }

  const fail = (reason: string) => {
    if (dead) return
    destroy()
    listener.fail(reason)
  }

  const after = (ms: number, run: () => void) => {
    const cancel = later(() => {
      stops.delete(cancel)
      run()
    }, ms)
    stops.add(cancel)
  }

  const flooding = (): boolean => {
    const now = performance.now()
    window = now - window.since > 1000 ? { since: now, count: 1 } : { since: window.since, count: window.count + 1 }
    return window.count > MESSAGES_PER_SECOND
  }

  const watch = (expected: number) => {
    const now = performance.now()
    const late = now - expected > PING_EVERY_MS
    if (askedAt !== null && !late && now - askedAt >= SILENCE_MS) return fail('unresponsive')
    if (askedAt === null || late) {
      askedAt = now
      channel.port1.postMessage({ t: 'ping' } satisfies HostMessage)
    }
    after(PING_EVERY_MS, () => watch(now + PING_EVERY_MS))
  }

  const refuse = (data: string) => {
    const [, id, i] = ASKED.exec(data) ?? []
    if (id === undefined) return fail('message too large')
    channel.port1.postMessage({ t: 'visited', id: Number(id), i: Number(i), errors: TOO_LARGE } satisfies HostMessage)
  }

  const receive = (data: unknown) => {
    if (dead) return
    if (flooding()) return fail('too many messages')
    if (typeof data !== 'string') return fail('unreadable message')
    if (data.length > MESSAGE_CHARS) return refuse(data)
    let message: GuestMessage
    try {
      message = v.parse(guestMessage, JSON.parse(data))
    } catch (cause) {
      return fail(`unreadable message: ${cause instanceof Error ? cause.message : String(cause)}`)
    }
    if (message.t === 'pong') askedAt = null
    else if (message.t === 'error') fail(message.message)
    else {
      if (message.t === 'ready') {
        ready = true
        watch(performance.now())
      }
      listener.message(message)
    }
  }

  channel.port1.onmessage = (event: MessageEvent<unknown>) => receive(event.data)
  frame.setAttribute('sandbox', 'allow-scripts')
  frame.setAttribute('title', 'plugin code')
  frame.hidden = true
  frame.src = REALM_PATH
  const opened = new Promise<void>((resolve) => frame.addEventListener('load', () => resolve(), { once: true }))
  document.body.append(frame)

  const hand = async () => {
    const bytes = await bundle
    if (dead) return
    after(READY_MS, () => {
      if (!ready) fail('did not start')
    })
    await opened
    if (!dead) frame.contentWindow?.postMessage(bytes, '*', [channel.port2])
  }
  hand().catch((cause: unknown) => fail(cause instanceof Error ? cause.message : String(cause)))

  return { post: (message) => channel.port1.postMessage(message), destroy }
}
