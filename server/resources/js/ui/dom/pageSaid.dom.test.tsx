import { afterAll, beforeEach, expect, test } from 'vitest'
import { later } from '../timers'
import { sayPages } from './pageSaid'

afterAll(sayPages())

const settle = () => new Promise<void>((done) => void later(done, 350))
const said = () => document.querySelector('[data-slot="page-said"]')?.textContent
const arrive = () => document.dispatchEvent(new CustomEvent('inertia:navigate'))
const show = (title: string, heading: string) => {
  document.title = title
  const element = document.body.querySelector('h1') ?? document.body.appendChild(document.createElement('h1'))
  element.textContent = heading
}
const turnTo = async (title: string, heading = title) => {
  arrive()
  show(title, heading)
  await settle()
}

beforeEach(() => turnTo('Tides'))

test('the page one loaded is read by the browser and not said twice, the next one is said politely', async () => {
  expect(said()).toBe('')
  await turnTo('Moon')

  expect(said()).toBe('Moon')
  expect(document.querySelector('[data-slot="page-said"]')?.getAttribute('aria-live')).toBe('polite')
})

test('the heading is said with the title where it tells more', async () => {
  await turnTo('Tides', 'Tides: “spring” (3)')
  expect(said()).toBe('Tides: “spring” (3)')
  await turnTo('Edit tide', 'Spring tide')
  expect(said()).toBe('Edit tide, Spring tide')
})

test('a title that changes while one stays, like a count, is not said', async () => {
  show('(3) Tides', '(3) Tides')
  await settle()

  expect(said()).toBe('Tides')
})

test('of two pages in one breath only the last one is said', async () => {
  arrive()
  await turnTo('Sun')

  expect(said()).toBe('Sun')
})
