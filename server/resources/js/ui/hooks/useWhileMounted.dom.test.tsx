import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, test, vi } from 'vitest'
import { useWhileMounted } from './useWhileMounted'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

test('what is followed is heard by the newest draw, and followed again only for another key', async () => {
  const stopped = vi.fn()
  const heard: string[] = []
  const tells: ((news: string) => void)[] = []
  function Listener({ draw, person }: { draw: string; person: string }) {
    useWhileMounted<string>(
      (tell) => {
        tells.push(tell)
        return stopped
      },
      (news) => heard.push(`${draw}: ${news}`),
      person,
    )
    return null
  }
  const root = createRoot(document.createElement('div'))
  await act(async () => root.render(<Listener draw="first" person="ada" />))
  await act(async () => root.render(<Listener draw="second" person="ada" />))

  tells[0]?.('mail')
  expect([heard, tells.length, stopped.mock.calls.length]).toEqual([['second: mail'], 1, 0])

  await act(async () => root.render(<Listener draw="third" person="grace" />))
  expect([tells.length, stopped.mock.calls.length]).toEqual([2, 1])
  await act(async () => root.unmount())
  expect(stopped).toHaveBeenCalledTimes(2)
})
