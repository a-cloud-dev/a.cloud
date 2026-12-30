import { act, useState } from 'react'
import { beforeEach, expect, test, vi } from 'vitest'
import type { InstanceSettingsView } from '@/types/api'
import { answerErrors, answerWith, control, draw, field, press, startPage, type } from '@/test-page'
import { later } from '@/ui/timers'
import { SettingsView } from './SettingsView'

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()), Head: () => null,
  usePage: () => ({ props: { me: { showsPosition: true }, passwordMinLength: 16 }, url: '/admin' }),
}))

const SETTINGS: InstanceSettingsView = { name: 'Acme Cloud', language: 'de', startPage: 'home', linksEnabled: true, linkExpiryDays: 14, linkPasswordRequired: true, nextcloudClients: true, ownPosition: false, logoVersion: null }

const settle = () => act(() => new Promise<void>((done) => void later(done, 20)))
const errorAt = (label: string) => field(label).getAttribute('aria-invalid')

beforeEach(startPage)

test('only a changed setting can be saved, and all of them are sent', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<SettingsView settings={SETTINGS} />)
  expect(control('Save changes').hasAttribute('disabled')).toBe(true)
  await type('Name of this server', 'Acme')
  await press('Save changes')
  await settle()

  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/admin/settings'), data: { name: 'Acme', language: 'de', startPage: 'home', linksEnabled: true, linkExpiryDays: 14, linkPasswordRequired: true, nextcloudClients: true } })
})

test('Nextcloud clients are switched off with the other settings', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<SettingsView settings={SETTINGS} />)
  await press('Allow Nextcloud clients')
  await press('Save changes')
  await settle()

  expect(seen[0]).toMatchObject({ method: 'put', data: { name: 'Acme Cloud', nextcloudClients: false } })
})

test('people change their job title and department only once that is switched on', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<SettingsView settings={SETTINGS} />)
  await press('Own job title and department')
  await press('Save changes')
  await settle()

  expect(seen[0]).toMatchObject({ method: 'put', data: { name: 'Acme Cloud', ownPosition: true } })
})

test('a refused name is marked until something is typed again', async () => {
  answerWith(() => answerErrors({ name: 'required' }))
  await draw(<SettingsView settings={SETTINGS} />)
  await type('Name of this server', 'x')
  await press('Save changes')
  await settle()
  expect(errorAt('Name of this server')).toBe('true')
  expect(control('Save changes').hasAttribute('disabled')).toBe(false)
  await type('Name of this server', 'Acme')

  expect(errorAt('Name of this server')).not.toBe('true')
})

function LogoArrives() {
  const [logoVersion, setLogoVersion] = useState<number | null>(null)
  return (
    <>
      <button type="button" onClick={() => setLogoVersion(2)}>
        Logo arrives
      </button>
      <SettingsView settings={{ ...SETTINGS, logoVersion }} />
    </>
  )
}

test('a new logo leaves what was typed and not saved yet', async () => {
  await draw(<LogoArrives />)
  await type('Name of this server', 'Acme')
  await press('Logo arrives')
  expect(field('Name of this server').value).toBe('Acme')
})
