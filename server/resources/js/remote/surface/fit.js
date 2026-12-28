const FIT_AGAIN_MS = 50

const tellHeight = (tellShell) => {
  const { body, documentElement } = document
  let told = -1
  let toldAt = -Infinity
  let waits = 0
  const tell = () => {
    waits = 0
    const height = Math.ceil(body.getBoundingClientRect().height)
    if (height === told) return
    told = height
    toldAt = performance.now()
    tellShell({ t: 'height', height })
  }
  const changed = () => {
    const rest = toldAt + FIT_AGAIN_MS - performance.now()
    if (rest <= 0) tell()
    else if (waits === 0) waits = setTimeout(tell, rest)
  }
  ;[documentElement, body].forEach(({ style }) => style.setProperty('height', 'auto'))
  if (getComputedStyle(body).display === 'block') body.style.setProperty('display', 'flow-root')
  new ResizeObserver(changed).observe(body, { box: 'border-box' })
}
