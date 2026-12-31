import { expect, test, type Page } from '@playwright/test'
import { timePasses } from '../e2e/support/moments.ts'
import { enter } from './shell.ts'
import { act, clear, EMPTY, get, heldIn, keys, openVault, put, steer, vaultOf } from './vault.ts'

test.beforeEach(async ({ page }) => enter(page))

const locksAskedFor = (page: Page) => page.evaluate(async () => (await navigator.locks.query()).pending?.filter(({ name }) => name?.includes('"held"')).length)

test('a store keeps bytes over a reload and names several at once', async ({ page }) => {
  const vault = await openVault(page)
  expect(await get(vault, ['a'])).toEqual({ value: [null] })
  expect(await put(vault, { 'keys/a': [1, 2], 'keys/b': [], other: [3] })).toEqual({ value: 'kept' })
  await page.reload()

  const again = await openVault(page)
  expect(await get(again, ['other', 'missing', 'keys/b', 'keys/a', 'other'])).toEqual({ value: [[3], null, [], [1, 2], [3]] })
  expect(await keys(again, 'keys/')).toEqual({ value: ['keys/a', 'keys/b'] })
  expect(await put(again, { other: [4] }, ['keys/a'])).toEqual({ value: 'kept' })
  expect(await keys(again)).toEqual({ value: ['keys/b', 'other'] })
})

test('only a sealed value and no key that could be taken along lie in the browser', async ({ page }) => {
  const vault = await openVault(page)
  await put(vault, { a: [...new TextEncoder().encode('a very secret text')] })

  const kept = await page.evaluate(async () => {
    const database = await new Promise<IDBDatabase>((resolve) => {
      const request = indexedDB.open('acloud-device')
      request.onsuccess = () => resolve(request.result)
    })
    const reading = database.transaction(['stores', 'values'])
    const [stores, values] = [reading.objectStore('stores').getAll(), reading.objectStore('values').getAll()]
    await new Promise((resolve) => (reading.oncomplete = resolve))
    const key: CryptoKey = stores.result[0].key
    const taken = await crypto.subtle.exportKey('raw', key).then(() => 'taken', () => 'refused')
    return { extractable: key.extractable, taken, text: new TextDecoder().decode(values.result[0].bytes) }
  })

  expect(kept).toMatchObject({ extractable: false, taken: 'refused' })
  expect(kept.text).not.toContain('secret')
})

test('values that were swapped or changed outside of the store are damaged', async ({ page }) => {
  const vault = await openVault(page)
  await put(vault, { a: [1], b: [2] })
  await page.evaluate(async () => {
    const database = await new Promise<IDBDatabase>((resolve) => {
      const request = indexedDB.open('acloud-device')
      request.onsuccess = () => resolve(request.result)
    })
    const names = database.transaction('values').objectStore('values').getAllKeys()
    await new Promise((resolve) => (names.onsuccess = resolve))
    const swapping = database.transaction('values', 'readwrite')
    const values = swapping.objectStore('values')
    const first = values.get(names.result[0] ?? '')
    first.onsuccess = () => values.put(first.result, names.result[1])
    await new Promise((resolve) => (swapping.oncomplete = resolve))
  })
  expect(await get(vault, ['a'])).toEqual({ value: [[1]] })
  expect(await get(vault, ['b'])).toEqual({ code: 'damaged' })
})

test('names with special signs are plain names, others are refused, and a change is all or nothing', async ({ page }) => {
  const vault = await openVault(page)
  expect(await put(vault, { ['__proto__']: [1], constructor: [2], '[1,"cabinet"]': [3], '../b': [4], '\u0000': [5] })).toEqual({ value: 'kept' })
  expect(await act(vault, `const [value] = await store.get(['__proto__']); return [...value]`)).toEqual({ value: [1] })
  expect(await act(vault, `await store.change({ put: new Map([['__proto__', new Uint8Array([7])]]) }); return [...(await store.get(['__proto__']))[0]]`)).toEqual({ value: [7] })
  expect(await get(vault, ['constructor', '[1,"cabinet"]', '\u0000'])).toEqual({ value: [[2], [3], [5]] })

  const good = `['good', new Uint8Array([1])]`
  for (const [bad, code] of [[`['', new Uint8Array(1)]`, 'invalid'], [`['x'.repeat(201), new Uint8Array(1)]`, 'invalid'], [`['\\ud800', new Uint8Array(1)]`, 'invalid'], [`['big', new Uint8Array(1048577)]`, 'too-large']])
    expect(await act(vault, `await store.change({ put: new Map([${good}, ${bad}]) })`)).toEqual({ code })
  expect(await get(vault, ['good'])).toEqual({ value: [null] })
})

test('a view on a larger memory sends only its own bytes', async ({ page }) => {
  const vault = await openVault(page)
  const kept = await act(vault, `const memory = new Uint8Array([9, 9, 1, 2, 9]); await store.change({ put: { a: memory.subarray(2, 4) } }); return [[...(await store.get(['a']))[0]], memory.length]`)
  expect(kept).toEqual({ value: [[1, 2], 5] })
})

test('a surface that names another person or app in a message learns nothing', async ({ page }) => {
  const cabinet = await openVault(page, '/apps/cabinet')
  await put(cabinet, { secret: [1] })
  const vault = await openVault(page)
  expect(await keys(vault)).toEqual({ value: [] })
  expect(await get(vault, ['secret'])).toEqual({ value: [null] })
  expect(await act(vault, `await store.change({ put: {}, delete: [], app: 'cabinet', person: 1 }); return store.keys()`)).toEqual({ value: [] })
  expect(await act(vault, `return new Promise((resolve) => { try { indexedDB.open('acloud-device').onsuccess = () => resolve('opened') } catch (cause) { resolve(cause.name) } })`)).toEqual({ value: 'SecurityError' })
  expect(await heldIn(page)).toEqual({ stores: 2, values: 1, bound: 2, usage: 2 })
})

test('many calls at once are answered in turn and the store has a limit', async ({ page }) => {
  const vault = await openVault(page)
  const many = await act(vault, `await Promise.all(Array.from({ length: 60 }, (_, at) => store.change({ put: { ['n' + at]: new Uint8Array([at]) } }))); return (await store.keys('n')).length`)
  expect(many).toEqual({ value: 60 })
  const filled = await act(vault, `const mega = new Uint8Array(1048576); for (let at = 0; at < 80; at += 8) await store.change({ put: Object.fromEntries(Array.from({ length: 8 }, (_, one) => ['m' + (at + one), mega])) })`)
  expect(filled).toEqual({ code: 'full' })
  expect(await act(vault, `return [(await store.keys('m')).length, (await store.keys('n')).length]`)).toEqual({ value: [56, 60] })
  expect(await act(vault, `await store.change({ delete: await store.keys('m') }); await store.change({ put: { again: new Uint8Array(1048576) } }); return 'kept'`)).toEqual({ value: 'kept' })
})

test('a surface that calls again and again is slowed down and not closed', async ({ page }) => {
  const vault = await openVault(page)
  expect(await act(vault, `for (let at = 0; at < 300; at += 1) await store.keys(); return 'still here'`)).toEqual({ value: 'still here' })
})

test('a surface in a floating window has the store of the same person and app', async ({ page }) => {
  await put(await openVault(page), { a: [1] })
  await page.goto('/apps/easel/timer?vault')
  await page.getByRole('button', { name: 'Start the tea timer' }).click()
  const tea = await vaultOf(page, 'Notes on the tea')
  expect(await get(tea, ['a'])).toEqual({ value: [[1]] })
  expect(await put(tea, { a: [2] })).toEqual({ value: 'kept' })
  expect(await get(await openVault(page), ['a'])).toEqual({ value: [[2]] })
})

test('two tabs are one device: they share the store, count together and wait for a lock', async ({ page, context }) => {
  const one = await openVault(page)
  const beside = await context.newPage()
  const two = await openVault(beside)
  const adding = `for (let at = 0; at < 20; at += 1) await store.lock('count', async () => { const [now] = await store.get(['count']); await store.change({ put: { count: new Uint8Array([(now?.[0] ?? 0) + 1]) } }) }); return 'done'`
  await Promise.all([act(one, adding), act(two, adding)])
  expect(await get(one, ['count'])).toEqual({ value: [[40]] })

  await one.evaluate(`void window.surface.store.lock('held', () => new Promise(() => {})); 0`)
  await one.evaluate(`window.surface.store.keys()`)
  let isIn = false
  const waiting = act(two, `return store.lock('held', async () => 'mine now')`).finally(() => (isIn = true))
  await expect.poll(() => locksAskedFor(beside)).toBe(1)
  expect(isIn).toBe(false)
  await page.goto('/files')
  expect(await waiting).toEqual({ value: 'mine now' })
})

test('a change that is broken off by the end of its tab leaves all or nothing', async ({ page, context }) => {
  const beside = await context.newPage()
  const two = await openVault(beside)
  await put(two, { first: [1] })
  await two.evaluate(`void window.surface.store.change({ put: Object.fromEntries(Array.from({ length: 200 }, (_, at) => ['cut' + at, new Uint8Array(20000)])) }); 0`)
  await beside.close()
  const vault = await openVault(page)
  expect([0, 200]).toContain((await act(vault, `return (await store.keys('cut')).length`)).value)
  expect(await get(vault, ['first'])).toEqual({ value: [[1]] })
})

test('a store the browser has thrown away says so and never looks new', async ({ page }) => {
  await put(await openVault(page), { a: [1] })
  await page.goto('/files')
  await page.evaluate(() => new Promise((resolve) => (indexedDB.deleteDatabase('acloud-device').onsuccess = resolve)))

  const vault = await openVault(page)
  expect(await get(vault, ['a'])).toEqual({ code: 'emptied' })
  expect(await put(vault, { a: [2] })).toEqual({ code: 'emptied' })
  expect(await clear(vault)).toEqual({ value: 'cleared' })
  expect(await get(vault, ['a'])).toEqual({ value: [null] })
  expect(await put(vault, { a: [3] })).toEqual({ value: 'kept' })
})

test('a store that vanishes under an open page says so', async ({ page }) => {
  const vault = await openVault(page)
  await put(vault, { a: [1] })
  await page.evaluate(() => new Promise((resolve) => (indexedDB.deleteDatabase('acloud-device').onsuccess = resolve)))
  expect(await get(vault, ['a'])).toEqual({ code: 'emptied' })
})

test('a newer version of the page in another tab makes the store unavailable, not empty', async ({ page, context }) => {
  const vault = await openVault(page)
  await put(vault, { a: [1] })
  const beside = await context.newPage()
  await beside.goto('/files')
  await beside.evaluate(() => new Promise((resolve) => (indexedDB.open('acloud-device', 99).onsuccess = resolve)))
  expect(await get(vault, ['a'])).toEqual({ code: 'unavailable' })
})

test('without the server a new page gets no store, an open one goes on', async ({ page }) => {
  const vault = await openVault(page)
  await put(vault, { a: [1] })
  await page.route('**/device-stores', (route) => route.abort())
  expect(await get(vault, ['a'])).toEqual({ value: [[1]] })
  const again = await openVault(page)
  expect(await get(again, ['a'])).toEqual({ code: 'unavailable' })
  await page.unroute('**/device-stores')
  await expect.poll(() => get(again, ['a']), { timeout: 10_000 }).toEqual({ value: [[1]] })
})

test('a surface that is refused or clears again and again asks the server once every few seconds', async ({ page }) => {
  await steer(page, 'app=easel&is=off')
  await page.clock.install()
  const vault = await openVault(page)
  await page.clock.pauseAt(Date.now() + 60_000)
  const refused = await act(vault, `const codes = new Set(); for (let at = 0; at < 60; at += 1) await store.keys().catch(({ code }) => codes.add(code)); return [...codes]`)
  expect(refused).toEqual({ value: ['unavailable'] })
  const { asked } = await steer(page, 'app=easel&is=open')
  expect(asked).toBeLessThanOrEqual(2)

  await vault.evaluate(`for (let at = 0; at < 60; at += 1) void window.surface.store.clear().catch(() => undefined); 0`)
  await timePasses(page, 3000)
  expect((await steer(page, '')).asked - asked).toBeLessThanOrEqual(2)
})

test('a page without a store asks the server nothing and loads no part of it', async ({ page }) => {
  const asked: string[] = []
  page.on('request', (request) => asked.push(request.url()))
  await openVault(page)
  expect(asked.filter((url) => url.includes('device-stores'))).toEqual([])
  expect((await steer(page, '')).asked).toBe(0)
})

test('a browser that refuses the key keeps no data and leaves no cookie', async ({ page }) => {
  await page.addInitScript(() => {
    const add = IDBObjectStore.prototype.add
    IDBObjectStore.prototype.add = function (value, key) {
      if (this.name === 'stores' && value.key instanceof CryptoKey) {
        sessionStorage.setItem('refused-key', 'yes')
        throw new DOMException('Cannot store the key', 'DataCloneError')
      }
      return add.call(this, value, key)
    }
  })
  expect(await put(await openVault(page), { secret: [1] })).toEqual({ code: 'unavailable' })
  expect(await page.evaluate(() => sessionStorage.getItem('refused-key'))).toBe('yes')
  expect(await heldIn(page)).toEqual(EMPTY)
  expect((await page.context().cookies()).filter(({ name }) => name.startsWith('acloud_kept_'))).toEqual([])
})

test('a browser that takes the key and does not keep it leaves nothing behind either', async ({ page }) => {
  await page.addInitScript(() => {
    const add = IDBObjectStore.prototype.add
    IDBObjectStore.prototype.add = function (value, key) {
      if (this.name !== 'stores' || key === undefined) return add.call(this, value, key)
      sessionStorage.setItem('lost-key', 'yes')
      return add.call(this.transaction.objectStore('about'), 'lost', 'lost')
    }
  })
  const lost = await put(await openVault(page), { secret: [1] })
  expect(await page.evaluate(() => sessionStorage.getItem('lost-key'))).toBe('yes')
  expect(await heldIn(page)).toEqual(EMPTY)
  expect((await page.context().cookies()).filter(({ name }) => name.startsWith('acloud_kept_'))).toEqual([])
  expect(lost).toEqual({ code: 'unavailable' })
})
