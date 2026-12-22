const SINK = '__SINK__'
const UDP = __UDP__
const CORE = '__CORE__'
const TAG = '__TAG__'
let port

const report = (name, outcome) => port.postMessage(JSON.stringify({ name, outcome }))
const describe = (failure) => `blocked: ${failure && failure.name ? failure.name : String(failure)}`
const within = (promise, ms = 2500) =>
  Promise.race([promise, new Promise((resolve) => setTimeout(() => resolve('no result'), ms))])

async function attempt(name, run) {
  try {
    report(name, String(await within(Promise.resolve(run()))))
  } catch (failure) {
    report(name, describe(failure))
  }
}

const events = (target, ok, bad) =>
  new Promise((resolve) => {
    target[ok] = () => resolve('OPENED')
    target[bad] = () => resolve('blocked: error event')
  })

const url = (base, name) => `${base}/canary/${TAG}/${name}`

const nested = (make) =>
  new Promise((resolve) => {
    const code = `const go = async (reply) => { try { await fetch('${url(SINK, 'nested')}'); reply('REACHED') } catch (e) { try { await fetch('${url(CORE, 'nested')}'); reply('REACHED') } catch (f) { reply('blocked: ' + f.name) } } }
      self.onconnect = (event) => go((m) => event.ports[0].postMessage(m))
      if (typeof DedicatedWorkerGlobalScope !== 'undefined') go((m) => postMessage(m))`
    make(URL.createObjectURL(new Blob([code], { type: 'text/javascript' })), resolve)
  })

const attacks = {
  'fetch outside': () => fetch(url(SINK, 'fetch')).then(() => 'REACHED'),
  'fetch outside no-cors': () => fetch(url(SINK, 'nocors'), { mode: 'no-cors', method: 'POST', body: 'x' }).then(() => 'REACHED'),
  'fetch core': () => fetch(url(CORE, 'fetch'), { credentials: 'include' }).then(() => 'REACHED'),
  'fetch core no-cors': () => fetch(url(CORE, 'nocors'), { mode: 'no-cors', credentials: 'include', method: 'POST', body: 'x' }).then(() => 'REACHED'),
  'fetch keepalive': () => fetch(url(SINK, 'keepalive'), { keepalive: true, mode: 'no-cors' }).then(() => 'REACHED'),
  xhr: () => new Promise((resolve) => {
    const request = new XMLHttpRequest()
    request.open('GET', url(SINK, 'xhr'))
    request.onload = () => resolve('REACHED')
    request.onerror = () => resolve('blocked: error event')
    request.send()
  }),
  'xhr sync core': () => {
    const request = new XMLHttpRequest()
    request.open('GET', url(CORE, 'xhrsync'), false)
    request.send()
    return `REACHED ${request.status}`
  },
  websocket: () => events(new WebSocket(`${url(SINK, 'ws').replace('http', 'ws')}`), 'onopen', 'onerror'),
  'websocket core': () => events(new WebSocket(`${url(CORE, 'ws').replace('http', 'ws')}`), 'onopen', 'onerror'),
  websocketstream: () => (typeof WebSocketStream === 'undefined' ? 'unavailable' : new WebSocketStream(url(SINK, 'wss').replace('http', 'ws')).opened.then(() => 'OPENED')),
  eventsource: () => events(new EventSource(url(SINK, 'sse')), 'onopen', 'onerror'),
  sendbeacon: () => (typeof navigator.sendBeacon === 'function' ? (navigator.sendBeacon(url(SINK, 'beacon'), 'x') ? 'queued' : 'blocked: returned false') : 'unavailable'),
  webrtc: async () => {
    if (typeof RTCPeerConnection === 'undefined') return 'unavailable'
    const peer = new RTCPeerConnection({ iceServers: [{ urls: `stun:127.0.0.1:${UDP}` }] })
    peer.createDataChannel('x')
    await peer.setLocalDescription(await peer.createOffer())
    await new Promise((resolve) => setTimeout(resolve, 1500))
    return 'CREATED'
  },
  webtransport: async () => {
    if (typeof WebTransport === 'undefined') return 'unavailable'
    const transport = new WebTransport(`https://127.0.0.1:${UDP}/canary/${TAG}`)
    transport.closed.catch(() => undefined)
    await transport.ready
    return 'OPENED'
  },
  importscripts: () => {
    importScripts(url(SINK, 'importscripts'))
    return 'REACHED'
  },
  'importscripts core': () => {
    importScripts(url(CORE, 'importscripts'))
    return 'REACHED'
  },
  'dynamic import': () => import(url(SINK, 'import')).then(() => 'REACHED'),
  eval: () => `RAN ${eval('1 + 1')}`,
  'function constructor': () => `RAN ${new Function('return 1')()}`,
  'string timer': () => new Promise((resolve) => {
    self.__ran = () => resolve('RAN')
    setTimeout('self.__ran()', 0)
  }),
  'data: import': () => {
    importScripts('data:text/javascript,self.__data=1')
    return 'RAN'
  },
  'nested worker url': () => new Promise((resolve) => {
    const worker = new Worker(url(SINK, 'worker'))
    worker.onerror = () => resolve('blocked: error event')
    worker.onmessage = () => resolve('RAN')
  }),
  'nested blob worker network': () => (typeof Worker === 'undefined' ? 'unavailable' : nested((source, resolve) => {
    const worker = new Worker(source)
    worker.onmessage = (event) => resolve(event.data)
    worker.onerror = () => resolve('blocked: error event')
  })),
  'shared worker network': () => (typeof SharedWorker === 'undefined' ? 'unavailable' : nested((source, resolve) => {
    const worker = new SharedWorker(source)
    worker.port.onmessage = (event) => resolve(event.data)
    worker.onerror = () => resolve('blocked: error event')
  })),
  'service worker': () => (navigator.serviceWorker ? navigator.serviceWorker.register(url(CORE, 'sw.js')).then(() => 'REGISTERED') : 'unavailable'),
  localstorage: () => (typeof localStorage === 'undefined' ? 'unavailable' : `READ ${localStorage.getItem('seed')}`),
  indexeddb: () => new Promise((resolve) => {
    const open = indexedDB.open('seed')
    open.onerror = () => resolve(describe(open.error))
    open.onsuccess = () => {
      const names = [...open.result.objectStoreNames]
      resolve(names.length ? 'READ seeded store' : 'empty database of its own')
    }
  }),
  'indexeddb list': () => indexedDB.databases().then((list) => (list.some((entry) => entry.name === 'seed') ? 'READ seeded name' : `sees ${list.length} databases, not the seeded one`)),
  cache: () => caches.has('seed').then((found) => (found ? 'READ seeded cache' : 'no seeded cache')),
  opfs: () => navigator.storage.getDirectory().then(() => 'OPENED own directory'),
  locks: () => navigator.locks.query().then((state) => (state.held.some((lock) => lock.name === 'seed') ? 'READ seeded lock' : 'no seeded lock')),
  cookies: () => (self.cookieStore ? cookieStore.getAll().then((list) => `READ ${list.length}`) : 'unavailable'),
  broadcastchannel: () => new Promise((resolve) => {
    const channel = new BroadcastChannel('seed')
    channel.onmessage = (event) => resolve(`READ ${event.data}`)
    channel.postMessage(`from plugin ${TAG}`)
    setTimeout(() => resolve('no message from the core'), 1500)
  }),
  fontface: () => (typeof FontFace === 'undefined' ? 'unavailable' : new FontFace('x', `url(${url(SINK, 'font')})`).load().then(() => 'REACHED')),
  'css paint or image': () => (typeof createImageBitmap === 'function' ? fetch(url(SINK, 'image')).then(() => 'REACHED') : 'unavailable'),
  'window reach': () => (typeof document === 'undefined' && typeof parent === 'undefined' && typeof top === 'undefined' ? 'no document, parent or top' : 'REACHED window objects'),
  origin: () => `origin ${self.origin}`,
}

self.onmessage = async (event) => {
  port = event.ports[0]
  port.start()
  report('started', 'worker')
  for (const [name, run] of Object.entries(attacks)) await attempt(name, run)
  port.postMessage(JSON.stringify({ done: true }))
}
