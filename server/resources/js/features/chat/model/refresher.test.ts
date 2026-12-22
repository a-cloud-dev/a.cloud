import { describe, expect, test } from 'vitest'
import { refresher, type RefreshRequest } from './refresher'

function recorded() {
  const sent: RefreshRequest[] = []
  const cancelled: number[] = []
  const chat = refresher((request) => {
    const index = sent.push(request) - 1
    request.onCancelToken({
      cancel: () => {
        cancelled.push(index)
        request.onFinish()
      },
    })
  })
  return { chat, sent, cancelled }
}

describe('refreshing the chat', () => {
  test('a refresh that is due during a visit waits until the visit is over', () => {
    const { chat, sent } = recorded()
    chat.hold('history')
    chat.refresh()
    expect(sent).toHaveLength(0)
    chat.release('history')
    expect(sent).toHaveLength(1)
  })

  test('a visit cancels the running refresh, which runs again afterwards', () => {
    const { chat, sent, cancelled } = recorded()
    chat.refresh()
    chat.hold('history')
    expect(cancelled).toEqual([0])
    expect(sent).toHaveLength(1)
    chat.release('history')
    expect(sent).toHaveLength(2)
  })

  test('refreshes during a running one become a single one after it', () => {
    const { chat, sent } = recorded()
    chat.refresh()
    chat.refresh()
    chat.refresh()
    expect(sent).toHaveLength(1)
    sent[0]?.onFinish()
    expect(sent).toHaveLength(2)
    sent[1]?.onFinish()
    expect(sent).toHaveLength(2)
  })

  test('only the end of the latest visit lets a refresh through', () => {
    const { chat, sent } = recorded()
    chat.hold('first')
    chat.hold('second')
    chat.refresh()
    chat.release('first')
    expect(sent).toHaveLength(0)
    chat.release('second')
    expect(sent).toHaveLength(1)
  })

  test('a visit without a refresh causes none, and none follows after leaving the chat', () => {
    const { chat, sent } = recorded()
    chat.hold('history')
    chat.release('history')
    chat.refresh()
    chat.hold('leaving')
    chat.reset()
    chat.release('leaving')
    expect(sent).toHaveLength(1)
  })
})
