const STORE_CALLS = 80
const STORE_WINDOW_MS = 1000

const storeOf = (ask) => {
  let from = 0
  let sent = 0
  const pace = async () => {
    const now = performance.now()
    if (now - from > STORE_WINDOW_MS) [from, sent] = [now, 0]
    sent += 1
    if (sent <= STORE_CALLS) return
    await new Promise((resolve) => setTimeout(resolve, from + STORE_WINDOW_MS - now + 1))
    await pace()
  }
  const act = (op, data) => pace().then(() => ask({ t: 'store', op, data }))
  let last = Promise.resolve()
  const inTurn = (op, data) => {
    const next = last.then(() => act(op, data))
    last = next.catch(() => undefined)
    return next
  }
  const listOf = (names) => {
    if (typeof names === 'string' || typeof names?.[Symbol.iterator] !== 'function') throw new TypeError('names are a list')
    return [...names]
  }
  const pairOf = ([name, value]) => {
    if (!(value instanceof Uint8Array)) throw new TypeError(`the value of ${name} is no Uint8Array`)
    return [name, value.slice()]
  }
  return Object.freeze({
    get: async (names) => {
      const wanted = listOf(names)
      const asked = [...new Set(wanted)]
      const found = await inTurn('get', asked)
      const values = new Map(asked.map((name, index) => [name, found[index]?.bytes]))
      return wanted.map((name) => values.get(name) && new Uint8Array(values.get(name)))
    },
    keys: (prefix = '') => inTurn('keys', prefix),
    change: async ({ put = {}, delete: gone = [] }) => {
      const pairs = put instanceof Map ? [...put] : Object.entries(put)
      return void (await inTurn('change', { put: pairs.map(pairOf), delete: listOf(gone) }))
    },
    beforeSignOut: async (sentence) => void (await inTurn('beforeSignOut', sentence)),
    clear: async () => void (await inTurn('clear', null)),
    lock: async (name, work) => {
      const held = await act('lock', name)
      try {
        return await work()
      } finally {
        await act('unlock', held).catch(() => undefined)
      }
    },
  })
}
