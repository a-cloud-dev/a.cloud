import type { Errors, GuestMessage, Json, Method } from '@a-cloud/ui/protocol'
import { callPlugin } from '@/http/pluginCall'
import { CALLS_PER_WINDOW } from '../limits.ts'
import { READING } from './reading.ts'
import { headers } from './navigate.ts'
import { within } from './rate.ts'

type Call = Extract<GuestMessage, { t: 'call' }>
type Over = () => boolean

type Deps = {
  plugin: string
  target: (path: string) => string | null
  mark: (method: Method) => Record<string, string>
  begin: () => Over
  sending: (call: Call, send: (call: Call, isHeld: boolean) => Promise<Errors>) => Promise<Errors>
  wordsFirst: (plugin: string, method: Method) => Promise<unknown>
  fail: (reason: string) => void
  answer: (call: Call, over: Over, said: { value: Json | undefined; errors: Errors }) => void
}

export function createRequests({ plugin, target, mark, begin, sending, wordsFirst, fail, answer }: Deps) {
  let calls: number[] = []
  return (call: Call): void => {
    const url = target(call.path)
    if (url === null) return
    const recent = within(calls, CALLS_PER_WINDOW)
    if (!recent) return fail('too many calls')
    calls = recent
    const only: Record<string, string> = { ...(call.only && { 'X-Plugin-Only': call.only.join(',') }), ...mark(call.method) }
    const over = begin()
    let value: Json | undefined
    const send = async (given: Call, isHeld: boolean) => {
      await wordsFirst(plugin, given.method)
      const said = await callPlugin({ method: given.method, url, data: given.data, headers: { ...headers(given.files), ...only, ...(isHeld && READING) } })
      value = said.value
      return said.errors
    }
    void sending(call, send).then((errors) => answer(call, over, { value, errors }))
  }
}
