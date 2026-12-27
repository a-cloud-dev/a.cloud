import { act } from 'react'
import { createInertiaApp } from '@inertiajs/react'
import { afterEach, expect, test } from 'vitest'
import { setLocale } from '@/i18n'
import ErrorPage from './Error'

type Told = { status: number; message: string; busy?: boolean }

async function show(url: string, error: Told) {
  document.body.innerHTML = '<div id="app"></div>'
  const props = { errors: {}, error, me: { id: 1 }, product: 'a.cloud', installedApps: [{ id: 'calendar', name: 'Calendar' }] }
  await act(async () => {
    await createInertiaApp({
      progress: false,
      page: { component: 'Error', url, version: null, props, flash: {}, rescuedProps: [], rememberedState: {} },
      resolve: () => ErrorPage,
    })
  })
}

const heading = () => document.querySelector('h1')?.textContent
const ways = () => [...document.querySelectorAll('main button, main a')].map((way) => way.textContent)

afterEach(() => setLocale('en'))

test('a busy app says so by its name and offers to try again before the way to the files', async () => {
  await show('/apps/calendar/week?day=3', { status: 503, message: 'Service Unavailable', busy: true })

  expect(heading()).toBe('Calendar is busy right now.')
  expect(ways()).toEqual(['Try again', 'Go to my files'])
})

test('the same in German, and with the name of the cloud where no app was asked for', async () => {
  await act(async () => setLocale('de'))
  await show('/files', { status: 503, message: 'Service Unavailable', busy: true })

  expect(heading()).toBe('a.cloud ist gerade ausgelastet.')
  expect(ways()).toEqual(['Erneut versuchen', 'Zu meinen Dateien'])
})

test('a broken page keeps its words and may be asked for again, a missing one not', async () => {
  await show('/apps/calendar', { status: 502, message: 'Bad Gateway' })
  expect(heading()).toBe('Something went wrong')
  expect(ways()).toEqual(['Try again', 'Go to my files'])

  await show('/apps/calendar', { status: 404, message: 'Not Found' })
  expect(ways()).toEqual(['Go to my files'])
})
