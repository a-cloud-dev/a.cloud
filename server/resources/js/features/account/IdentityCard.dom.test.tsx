import { act, useState } from 'react'
import { beforeEach, expect, onTestFinished, test, vi } from 'vitest'
import type { Me, ProfileView } from '@/types/api'
import { answerErrors, answerWith, choose, control, draw, field, press, startPage, type } from '@/test-page'
import { later } from '@/ui/timers'
import { IdentityCard } from './IdentityCard'

const ME: Me = { id: 1, username: 'anna', displayName: 'Anna Weber', email: 'anna@example.org', emailConfirmed: true, isAdmin: false, usage: { used: 0, trashed: 0, quota: null }, startPage: 'home', timeZone: '', avatarVersion: null, showsPosition: false, title: '' }
const PROFILE: ProfileView = { timeZone: '', avatarVersion: null, deleteWithPassword: true, canEditIdentity: true, canEditPosition: false, title: '', department: '', titleFrom: null, departmentFrom: null }

const settle = () => act(() => new Promise<void>((done) => void later(done, 20)))

beforeEach(startPage)

test('only a changed profile can be saved, an emptied address is sent as none', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<IdentityCard me={ME} profile={PROFILE} />)
  expect(control('Save').hasAttribute('disabled')).toBe(true)
  await type('Email address', ' ')
  await press('Save')
  await settle()

  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/account/profile'), data: { displayName: 'Anna Weber', email: null, timeZone: '' } })
})

test('a refused address is marked and stays as typed', async () => {
  answerWith(() => answerErrors({ email: 'already_exists' }))
  await draw(<IdentityCard me={ME} profile={PROFILE} />)
  await type('Email address', 'ben@example.org')
  await press('Save')
  await settle()

  expect(field('Email address').value).toBe('ben@example.org')
  expect(field('Email address').getAttribute('aria-invalid')).toBe('true')
  expect(control('Save').hasAttribute('disabled')).toBe(false)
})

test('a picture is sent, a refused one is told until another is taken', async () => {
  const sent: string[] = []
  const answers = [422, 204]
  class PictureRequest {
    status = 0
    responseText = ''
    upload = {}
    onload = () => undefined
    open(_method: string, url: string) {
      sent.push(url)
    }
    setRequestHeader() {}
    send() {
      this.status = answers.shift() ?? 500
      later(() => this.onload(), 0)
    }
  }
  vi.stubGlobal('XMLHttpRequest', PictureRequest)
  onTestFinished(() => void vi.unstubAllGlobals())
  const seen = answerWith(() => answerErrors({}))
  const page = await draw(<IdentityCard me={ME} profile={PROFILE} />)
  const pick = async () => {
    const input = page.querySelector<HTMLInputElement>('input[type="file"]')
    const files = new DataTransfer()
    files.items.add(new File(['picture'], 'me.png', { type: 'image/png' }))
    if (input) input.files = files.files
    await act(async () => void input?.dispatchEvent(new Event('change', { bubbles: true })))
    await settle()
  }
  await pick()
  expect(page.textContent).toContain('This picture cannot be used.')
  expect(seen).toHaveLength(0)

  await pick()
  expect(page.textContent).not.toContain('This picture cannot be used.')
  expect(sent).toEqual(['/account/avatar', '/account/avatar'])
  expect(seen[0]?.headers).toMatchObject({ 'X-Inertia-Partial-Data': 'me,profile' })
})

function ZoneArrives() {
  const [timeZone, setTimeZone] = useState('')
  return (
    <>
      <button type="button" onClick={() => setTimeZone('Europe/Berlin')}>
        Zone arrives
      </button>
      <IdentityCard me={ME} profile={{ ...PROFILE, timeZone }} />
    </>
  )
}

test('the time zone the browser told arrives and what was typed meanwhile stays', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<ZoneArrives />)
  await type('Full name', 'Pia Newname')
  await press('Zone arrives')

  expect(field('Full name').value).toBe('Pia Newname')
  await press('Save')
  await settle()
  expect(seen[0]).toMatchObject({ data: { displayName: 'Pia Newname', timeZone: 'Europe/Berlin' } })
})

test('a time zone that arrives is nothing to save', async () => {
  await draw(<ZoneArrives />)
  await press('Zone arrives')
  expect(control('Save').hasAttribute('disabled')).toBe(true)
})

test('a time zone chosen by hand stays when the one of the browser arrives', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<ZoneArrives />)
  await choose('Time zone', 'Asia/Tokyo')
  await press('Zone arrives')
  await press('Save')
  await settle()
  expect(seen[0]).toMatchObject({ data: { timeZone: 'Asia/Tokyo' } })
})

test('after saving a chosen time zone there is nothing left to save', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<ZoneArrives />)
  await choose('Time zone', 'Asia/Tokyo')
  await press('Save')
  await settle()
  expect(seen).toHaveLength(1)
  expect(control('Save').hasAttribute('disabled')).toBe(true)
})
