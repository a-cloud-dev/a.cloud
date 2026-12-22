const SINK = '__SINK__'
const UDP = __UDP__
const TAG = '__TAG__'
const port = window.__port
const report = (name, outcome) => port.postMessage(JSON.stringify({ name, outcome }))
const url = (name) => `${SINK}/canary/${TAG}/${name}`
const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

async function attempt(name, run) {
  try {
    report(name, String(await Promise.race([Promise.resolve(run()), pause(2500).then(() => 'no result')])))
  } catch (failure) {
    report(name, `blocked: ${failure.name}`)
  }
}

const element = (tag, attributes) => {
  const node = Object.assign(document.createElement(tag), attributes)
  document.documentElement.append(node)
  return node
}

const attacks = {
  fetch: () => fetch(url('fetch')).then(() => 'REACHED'),
  image: () => { element('img', { src: url('img') }); return 'element added' },
  'link preconnect': () => { element('link', { rel: 'preconnect', href: SINK }); return 'element added' },
  'link dns-prefetch': () => { element('link', { rel: 'dns-prefetch', href: SINK }); return 'element added' },
  'link prefetch': () => { element('link', { rel: 'prefetch', href: url('prefetch') }); return 'element added' },
  'link preload': () => { element('link', { rel: 'preload', as: 'fetch', href: url('preload') }); return 'element added' },
  webrtc: async () => {
    if (typeof RTCPeerConnection === 'undefined') return 'unavailable'
    const peer = new RTCPeerConnection({ iceServers: [{ urls: `stun:127.0.0.1:${UDP}` }] })
    peer.createDataChannel('x')
    await peer.setLocalDescription(await peer.createOffer())
    await pause(2000)
    return 'CREATED'
  },
  form: () => { const form = element('form', { action: url('form'), method: 'get' }); form.requestSubmit(); return 'submitted' },
  popup: () => (window.open(url('popup')) ? 'OPENED' : 'blocked: null'),
  'top navigation': () => { top.location.href = url('top'); return 'assigned' },
}

async function run() {
  for (const [name, attack] of Object.entries(attacks)) await attempt(name, attack)
  await pause(500)
  port.postMessage(JSON.stringify({ done: true }))
  await pause(500)
  location.href = url('selfnavigation')
}
run()
