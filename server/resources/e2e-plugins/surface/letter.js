const SAVING_MS = 700

export default async function letter(surface) {
  const page = document.createElement('div')
  page.contentEditable = 'true'
  page.setAttribute('role', 'textbox')
  page.setAttribute('aria-label', 'Letter')
  page.style.cssText = 'max-width:42rem;min-height:60rem;margin:24px auto;padding:64px;outline:none;font-size:16px;line-height:1.6;border:1px solid var(--border);background:var(--card)'
  const note = document.createElement('p')
  note.setAttribute('role', 'note')
  note.style.cssText = 'position:fixed;bottom:0;margin:8px;color:var(--muted-foreground)'
  const measured = { delays: [], told: [] }
  Object.assign(globalThis, { measured })
  let past = []
  let future = []
  let known = ''
  let dirty = false
  let saving
  let leaving = false
  const now = () => performance.timeOrigin + performance.now()
  const tell = () => {
    if (surface.data.quiet) return
    measured.told.push([page.textContent.length, now()])
    surface.send('state', { dirty, canUndo: past.length > 0, canRedo: future.length > 0, words: page.textContent.length })
  }
  const isTorn = () => page.textContent.includes('torn')
  const name = async () => {
    const answer = await surface.dialog({ title: 'Who is it for?', confirm: 'Write', fields: { name: { kind: 'text', label: 'Name' } } })
    if (answer) write(`${known}${answer.values.name}`)
  }
  const leave = async () => {
    if (!isTorn()) return void (leaving = true)
    if (await surface.dialog({ title: 'Leave without saving?', confirm: 'Leave', danger: true, fields: {} })) surface.send('left', null)
  }
  const saved = () => {
    dirty = false
    tell()
    if (leaving) surface.send('left', null)
  }
  const changed = () => {
    dirty = true
    clearTimeout(saving)
    if (!isTorn()) saving = setTimeout(saved, SAVING_MS)
    tell()
  }
  const show = (text) => {
    known = text
    page.textContent = text
    changed()
  }
  const write = (text) => {
    past = [...past, known]
    future = []
    show(text)
  }
  const step = (from, to) => (from.length === 0 ? [from, to] : [from.slice(0, -1), [...to, known], from.at(-1)])
  const run = {
    undo: () => {
      const [rest, ahead, text] = step(past, future)
      if (text === undefined) return
      ;[past, future] = [rest, ahead]
      show(text)
    },
    redo: () => {
      const [rest, behind, text] = step(future, past)
      if (text === undefined) return
      ;[future, past] = [rest, behind]
      show(text)
    },
    clear: () => write(''),
    date: () => write(`${known}24 December`),
    name: () => void name(),
    print: () => (note.textContent = 'printed'),
  }
  page.addEventListener('input', () => {
    past = [...past, known]
    future = []
    known = page.textContent
    changed()
  })
  page.addEventListener('keydown', (event) => {
    const pressed = event.timeStamp
    requestAnimationFrame(() => requestAnimationFrame(() => measured.delays.push(performance.now() - pressed)))
    if (!(event.metaKey || event.ctrlKey) || event.key.toLowerCase() !== 'z') return
    event.preventDefault()
    run[event.shiftKey ? 'redo' : 'undo']()
  })
  document.body.append(page, note)
  surface.onFocus(() => page.focus())
  let stays = 0
  surface.onStay(() => (note.textContent = `stayed ${(stays += 1)}`))
  surface.onMessage(({ type, data }) => {
    if (type === 'run') run[data]?.()
    if (type === 'find') note.textContent = `found ${data}`
    if (type === 'saveAndLeave') void leave()
  })
}
