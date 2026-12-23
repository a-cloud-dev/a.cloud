import { act } from 'react'
import { describe, expect, test, vi } from 'vitest'
import { draw } from './testing.dom.tsx'

const asked: string[] = []

vi.mock('@/http/mail', () => ({
  loadMail: ({ plugin, message }: { plugin: string; message: string }) => {
    asked.push(`${plugin}/${message}`)
    return Promise.resolve({ blocks: [{ kind: 'paragraph', spans: [{ text: 'Dear reader' }] }], remotePictures: 0, showsPictures: false, sender: 'a@example.org', isCut: false })
  },
  allowMailPictures: () => Promise.reject(new Error('unused')),
}))

describe('a mail body of a page', () => {
  test('is loaded by the cloud for the app that shows it', async () => {
    const { container } = await draw([[2, 'MailBody', { message: '7' }, [], []]])
    await act(() => import('./mail.tsx'))
    await act(async () => undefined)
    expect(asked).toHaveLength(1)
    expect(asked[0]).toMatch(/\/7$/)
    expect(container.textContent).toContain('Dear reader')
  })
})
