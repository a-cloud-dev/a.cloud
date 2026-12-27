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
  const realm = startRealm(Promise.resolve(new Uint8Array()), listener)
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

const deaf = { message: () => undefined, fail: () => undefined }

test('the sandbox is opened while the code of the page is still on its way', () => {
  const realm = startRealm(new Promise(() => undefined), deaf)

  expect(document.querySelector('iframe')?.getAttribute('src')).toBe('/plugin-realm')
  realm.destroy()
  expect(document.querySelector('iframe')).toBeNull()
})

test('code that does not arrive closes the sandbox and says why', async () => {
  const fail = vi.fn<Listener['fail']>()

  startRealm(Promise.reject(new Error('the bundle is not the installed one')), { ...deaf, fail })

  await vi.waitFor(() => expect(fail).toHaveBeenCalledExactlyOnceWith('the bundle is not the installed one'))
  expect(document.querySelector('iframe')).toBeNull()
})

test('a sandbox that never opens is given up, although the code has arrived', async () => {
  vi.useFakeTimers()
  vi.spyOn(HTMLIFrameElement.prototype, 'addEventListener').mockReturnValue(undefined)
  const fail = vi.fn<Listener['fail']>()

  startRealm(Promise.resolve(new Uint8Array()), { ...deaf, fail })
  await vi.advanceTimersByTimeAsync(60_000)

  expect(fail).toHaveBeenCalledExactlyOnceWith('did not start')
  vi.useRealTimers()
})
