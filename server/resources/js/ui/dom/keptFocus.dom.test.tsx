import { afterAll, beforeEach, expect, test } from 'vitest'
import { later } from '../timers'
import { keepFocus } from './keptFocus'

afterAll(keepFocus())

const row = (name: string) => `<li><input aria-label="${name}"><button id="${name}">Remove</button></li>`

beforeEach(() => {
  history.replaceState(null, '', '/tides')
  document.body.innerHTML = `<div id="app"><nav><button>Side</button><hr role="separator" tabindex="0"></nav><main id="main" tabindex="-1"><section><ul>${row('first')}${row('second')}</ul><button id="add">Add</button></section></main></div><div id="over"><button id="outside">Outside</button></div>`
})

const at = (id: string) => document.getElementById(id)
const settle = () => new Promise<void>((done) => void later(done, 5))
const removeWithFocus = async (id: string) => {
  at(id)?.focus()
  at(id)?.closest('li, button')?.remove()
  await settle()
}

test('when the row one stands in is taken away, the keyboard goes on with the next row and never opens a text field', async () => {
  await removeWithFocus('first')
  expect(document.activeElement?.id).toBe('second')
})

test('when an entry of its menu takes the row away, the keyboard goes on with the next row too', async () => {
  const menu = document.createElement('div')
  menu.innerHTML = '<div role="menu" aria-labelledby="first"><div role="menuitem" tabindex="-1" id="entry">Remove</div></div>'
  document.body.append(menu)
  at('entry')?.focus()
  menu.remove()
  at('first')?.closest('li')?.remove()
  await settle()
  expect(document.activeElement?.id).toBe('second')
})

test('after the last row it goes on with what follows the list', async () => {
  await removeWithFocus('second')
  await removeWithFocus('first')
  expect(document.activeElement?.id).toBe('add')
})

test('when nothing follows it goes back to what stands before', async () => {
  await removeWithFocus('add')
  expect(document.activeElement?.id).toBe('second')
})

test('when nothing is left the page itself has it', async () => {
  at('first')?.focus()
  at('main')?.replaceChildren('Empty')
  await settle()
  expect(document.activeElement?.id).toBe('main')
})

test('when a new page takes the place of the old one the keyboard starts at its content', async () => {
  at('first')?.focus()
  const next = document.createElement('button')
  at('main')?.replaceChildren(next)
  await settle()
  expect(document.activeElement?.id).toBe('main')
})

test('on another page the keyboard starts at its content and not in its middle', async () => {
  at('first')?.focus()
  history.pushState(null, '', '/moon')
  at('main')?.replaceChildren(document.createElement('button'))
  await settle()
  expect(document.activeElement?.id).toBe('main')
})

test('it leaves alone what somebody put the focus on, and what is over the page', async () => {
  at('first')?.focus()
  at('first')?.closest('li')?.remove()
  at('outside')?.focus()
  await settle()
  expect(document.activeElement?.id).toBe('outside')

  await removeWithFocus('outside')
  expect(document.activeElement).toBe(document.body)
})

test('what was left before it went away does not draw the keyboard back', async () => {
  at('first')?.focus()
  at('first')?.blur()
  await settle()
  at('first')?.closest('li')?.remove()
  await settle()
  expect(document.activeElement).toBe(document.body)
})

test('a button that waits for an answer has the keyboard again afterwards, or hands it on when it goes', async () => {
  const button = document.querySelector<HTMLButtonElement>('#second')
  const wait = async () => {
    button?.focus()
    button?.setAttribute('disabled', '')
    button?.blur()
    await settle()
  }
  await wait()
  button?.removeAttribute('disabled')
  await settle()
  expect(document.activeElement?.id).toBe('second')

  await wait()
  button?.closest('li')?.remove()
  await settle()
  expect(document.activeElement?.id).toBe('first')
})
