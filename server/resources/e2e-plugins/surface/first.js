const FONT = 'Harbour Sans'

async function font({ assets }) {
  const face = await new FontFace(FONT, `url("${assets}later.woff2")`).load()
  document.fonts.add(face)
  return document.fonts.check(`16px "${FONT}"`) ? 'font' : 'no font'
}

async function worker({ assets }) {
  const script = await (await fetch(`${assets}worker.js`)).blob()
  const address = URL.createObjectURL(script)
  const running = new Worker(address)
  try {
    return await new Promise((resolve, reject) => {
      running.addEventListener('message', ({ data }) => resolve(data))
      running.addEventListener('error', () => reject(new Error('no worker')))
      running.postMessage(null)
    })
  } finally {
    running.terminate()
    URL.revokeObjectURL(address)
  }
}

async function engine({ assets }) {
  const { instance } = await WebAssembly.instantiateStreaming(fetch(`${assets}later.wasm`))
  return instance instanceof WebAssembly.Instance ? 'engine' : 'no engine'
}

const said = (work) => work.catch((failure) => String(failure))

function pressed(label, act) {
  const button = document.createElement('button')
  const output = document.createElement('output')
  button.textContent = label
  button.addEventListener('click', async () => {
    output.textContent = await said(act())
  })
  return [button, output]
}

export default function first(surface) {
  const words = document.createElement('textarea')
  words.setAttribute('aria-label', 'Words')
  const more = async () => `more of ${(await import('./later.js')).edition}`
  const rest = async () => (await Promise.all([font, worker, engine].map((load) => said(load(surface))))).join(', ')
  document.body.append(words, ...pressed('Ask for more', more), ...pressed('Load the rest', rest))
}
