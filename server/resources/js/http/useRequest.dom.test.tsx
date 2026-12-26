import { act } from 'react'
import { expect, test } from 'vitest'
import { draw, press } from '@/test-page'
import { useRequest } from './useRequest'

type Wait = { answer: (value: string) => void; refuse: (cause: unknown) => void }

function Probe({ waits }: { waits: Wait[] }) {
  const { result, error, busy, run, reset } = useRequest<string>()
  return (
    <>
      <button onClick={() => void run(() => new Promise<string>((answer, refuse) => void waits.push({ answer, refuse })))}>Ask</button>
      <button onClick={reset}>Forget</button>
      <output>{busy ? 'busy' : (error ?? result ?? 'nothing')}</output>
    </>
  )
}

const shown = () => document.querySelector('output')?.textContent

test('only the newest call counts', async () => {
  const waits: Wait[] = []
  await draw(<Probe waits={waits} />)
  await press('Ask')
  await press('Ask')
  await act(async () => waits[1]?.answer('new'))
  await act(async () => waits[0]?.answer('old'))

  expect(shown()).toBe('new')
})

test('an answer that is no longer wanted is not shown', async () => {
  const waits: Wait[] = []
  await draw(<Probe waits={waits} />)
  await press('Ask')
  await press('Forget')
  await act(async () => waits[0]?.answer('late'))

  expect(shown()).toBe('nothing')
})

test('a failure is told in words, a dropped call is none', async () => {
  const waits: Wait[] = []
  await draw(<Probe waits={waits} />)
  await press('Ask')
  await act(async () => waits[0]?.refuse({ code: 'invalid' }))
  expect(shown()).toBe('This value is not valid')
  await press('Ask')
  await act(async () => waits[1]?.refuse(new DOMException('', 'AbortError')))

  expect(shown()).toBe('nothing')
})
