import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, test } from 'vitest'
import type { StoreConnectionView, StoreOfferView } from '@/types/api'
import { loadLocale, setLocale } from '@/i18n'
import { InstallDialog } from './InstallDialog'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root

beforeEach(() => {
  const container = document.createElement('div')
  document.body.append(container)
  root = createRoot(container)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
  setLocale('en')
})

const connection = (consumer: string, changes: Partial<StoreConnectionView>): StoreConnectionView => ({
  name: 'Stock',
  title: 'Read the stock',
  hint: 'From Stock: Sees all goods',
  isChanging: false,
  isPersonal: false,
  edge: { consumer, consumerDigest: 'a', interface: 'acme:stock/goods@1.0.0', provider: 'stock', providerDigest: 'b', export: 'acme:stock/goods@1.0.0', required: true },
  isNew: false,
  isTurnedOff: false,
  ...changes,
})

const offer = (changes: Partial<StoreOfferView>): StoreOfferView => ({
  registryId: 'r',
  sha256: 's',
  revision: 1,
  permissions: [],
  connections: [],
  choices: [],
  subscriptions: [],
  isAskingForMore: false,
  isSendingPersonalData: false,
  isNewlyTakingCopies: false,
  turnsOn: false,
  blocked: null,
  refused: null,
  ...changes,
})

const show = (shown: StoreOfferView) => act(async () => root.render(<InstallDialog id="shop" name="Shop" offer={shown} source="Fixtures" isUpdate={false} onClose={() => undefined} />))
const rights = () => document.querySelector('[role="dialog"] ul')?.textContent ?? ''

describe('what an app may do in another app', () => {
  test('is told in the words of that app, and that it only reads', async () => {
    await show(offer({ connections: [connection('shop', {})] }))

    expect(rights()).toContain('Read the stock')
    expect(rights()).toContain('From Stock: Sees all goods')
    expect(rights()).toContain('Only reads')
  })

  test('is not called reading when it changes something', async () => {
    await show(offer({ connections: [connection('shop', { isChanging: true })] }))

    expect(rights()).not.toContain('Only reads')
  })

  test('is left out while it is turned off', async () => {
    await show(offer({ connections: [connection('shop', { isTurnedOff: true })] }))

    expect(rights()).not.toContain('Read the stock')
  })
})

test('an app that could send personal data away is warned about', async () => {
  await show(offer({}))
  expect(document.body.textContent).not.toContain('sees personal data')

  await show(offer({ isSendingPersonalData: true }))
  expect(document.body.textContent).toContain('sees personal data')
})

test('an update that begins to take copies of files says so', async () => {
  await show(offer({}))
  expect(document.body.textContent).not.toContain('copies of files')

  await show(offer({ isNewlyTakingCopies: true }))
  expect(document.body.textContent).toContain('copies of files')
})

test.each([
  ['other_author', 'Diese Version von shop ist nicht vom Autor der installierten App.'],
  ['former_author', 'Diese Version von shop ist mit einem früheren Schlüssel ihres Autors signiert. Warte auf eine neue Version.'],
  ['left_by_other_author', 'Diese Version ist nicht vom Autor der App shop, deren Daten noch hier sind. Lösche diese Daten zuerst im App Store.'],
])('a refusal by the author is said in the language of the page: %s', async (management, words) => {
  await loadLocale('de')
  setLocale('de')
  await show(offer({ blocked: 'This version is refused.', refused: { management, app: 'shop' } }))
  expect(document.querySelector('[role=alert]')?.textContent).toContain(words)
  expect(document.body.textContent).not.toContain('This version is refused.')
})
