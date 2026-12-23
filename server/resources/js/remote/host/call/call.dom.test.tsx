import { act } from 'react'
import { afterEach, describe, expect, test } from 'vitest'
import { draw } from '../testing.dom.tsx'
import { closeCall, report } from './store'

afterEach(() => act(() => closeCall()))

describe('a call element of a page', () => {
  test('opens the call of the shell and hears how it goes', async () => {
    const { sent } = await draw([[2, 'CallRoom', { room: '!a', title: 'Ada' }, ['joined', 'people', 'left'], []]])
    await act(async () => report({ name: 'joined' }))
    await act(async () => report({ name: 'people', names: ['Ada', 'Bob'] }))
    await act(async () => closeCall())
    expect(sent).toEqual([['joined', null], ['people', ['Ada', 'Bob']], ['left', null]])
  })
})
