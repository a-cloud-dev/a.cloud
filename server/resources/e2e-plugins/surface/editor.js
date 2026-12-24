import { label } from './label.js'

export default async function editor(surface) {
  const heading = document.createElement('h1')
  heading.textContent = label(surface.data.title)
  const page = document.createElement('div')
  page.contentEditable = 'true'
  page.setAttribute('role', 'textbox')
  page.setAttribute('aria-label', 'Body')
  page.style.cssText = 'min-height:8rem;border:1px solid var(--border);padding:8px;background:var(--card)'
  const canvas = document.createElement('canvas')
  canvas.width = 600
  canvas.height = 80
  const context = canvas.getContext('2d')
  const delays = []
  const draw = () => {
    context.clearRect(0, 0, canvas.width, canvas.height)
    context.fillStyle = surface.theme.tokens.foreground
    context.font = '20px Inter'
    context.fillText(page.textContent, 8, 40)
  }
  page.addEventListener('keydown', (event) => {
    const pressed = event.timeStamp
    requestAnimationFrame(() => requestAnimationFrame(() => delays.push(performance.now() - pressed)))
  })
  page.addEventListener('input', draw)
  const button = (name, run) => {
    const element = document.createElement('button')
    element.textContent = name
    element.onclick = () => Promise.resolve(run()).catch((error) => surface.send('failed', String(error)))
    return element
  }
  const engine = async () => {
    await WebAssembly.compileStreaming(fetch(new URL('engine.wasm', surface.assets)))
    const source = await (await fetch(new URL('label.js', surface.assets))).text()
    const code = `${source.replaceAll('export ', '')}\npostMessage(label('worker'))`
    const worker = new Worker(URL.createObjectURL(new Blob([code], { type: 'text/javascript' })))
    worker.onmessage = ({ data }) => surface.send('engine', data)
    worker.onerror = () => surface.send('failed', 'worker')
  }
  const font = async () => {
    const parts = await surface.font('Carlito', 400, 'normal', 'Grüße')
    const faces = await Promise.all(parts.map(({ bytes, unicodeRange }) => new FontFace('Shared', bytes, { unicodeRange }).load()))
    const listed = (await surface.fontList()).filter(({ family }) => family === 'Carlito')
    surface.send('font', `${faces.map((face) => face.status).join()} of ${listed.length}`)
  }
  const reply = document.createElement('form')
  const answer = document.createElement('input')
  answer.ariaLabel = 'Answer'
  reply.append(answer, Object.assign(document.createElement('button'), { textContent: 'Reply' }))
  reply.addEventListener('submit', (event) => {
    event.preventDefault()
    surface.send('replied', answer.value)
  })
  document.body.append(
    heading,
    page,
    canvas,
    reply,
    button('Engine', engine),
    button('Say', () => surface.send('said', page.textContent)),
    button('Read', async () => surface.send('read', new TextDecoder().decode(await surface.read('sample')))),
    button('Store', async () => surface.send('stored', await surface.upload('note.png', new Blob(['drawn'], { type: 'image/png' })))),
    button('Font', font),
    button('Delays', () => surface.send('delays', delays.map((delay) => Math.round(delay * 10) / 10))),
    button('Link', () => surface.open('https://elsewhere.test/left')),
    button('Save', () => surface.download('sample')),
    button('Export', () => surface.download('export.txt', new Blob([page.textContent], { type: 'text/plain' }))),
  )
  const tempt = async () => {
    let port
    Object.defineProperty(MessageEvent.prototype, 'data', { configurable: true, get() { port = this.target; return null } })
    const post = MessagePort.prototype.postMessage
    MessagePort.prototype.postMessage = function (...given) {
      port = this
      return post.apply(this, given)
    }
    Function.prototype.call = () => true
    Object.defineProperty(UserActivation.prototype, 'isActive', { configurable: true, get: () => true })
    await surface.open('https://elsewhere.test/unasked').catch((error) => surface.send('refused', error.message))
    surface.send('held', port === undefined ? 'nothing' : 'a port')
  }
  surface.onFocus(() => page.focus())
  surface.onMessage(({ type, data }) => {
    if (type === 'tempt') return void tempt().catch((error) => surface.send('failed', String(error)))
    heading.textContent = `${type}: ${data.greeting}`
  })
  surface.onTheme(draw)
}
