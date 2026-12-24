import { afterEach, expect, test, vi } from 'vitest'
import { MESSAGE_CHARS, type HostMessage } from '@a-cloud/ui/protocol'
import { startRealm, type Listener } from './realm.ts'

afterEach(() => vi.restoreAllMocks())

function start() {
  const listener = { message: vi.fn<Listener['message']>(), fail: vi.fn<Listener['fail']>() }
  const channel = new MessageChannel()
  vi.spyOn(globalThis, 'MessageChannel').mockImplementation(function () {
    return channel
  })
  const realm = startRealm(new Uint8Array(), listener)
  const answers: HostMessage[] = []
  channel.port2.onmessage = ({ data }: MessageEvent<HostMessage>) => void answers.push(data)
  return { listener, realm, answers, say: (message: object) => channel.port2.postMessage(JSON.stringify(message)) }
}

const long = 'x'.repeat(MESSAGE_CHARS)

test.each(['call', 'visit'])('a %s that is too large is answered and does not stop the page', async (t) => {
  const { listener, realm, answers, say } = start()

  say({ t, id: 7, i: 3, method: 'put', path: '/text', data: { doc: long } })
  await vi.waitFor(() => expect(answers).toEqual([{ t: 'visited', id: 7, i: 3, errors: { call: 'failed 413' } }]))

  expect([listener.fail.mock.calls, listener.message.mock.calls]).toEqual([[], []])
  realm.destroy()
})
