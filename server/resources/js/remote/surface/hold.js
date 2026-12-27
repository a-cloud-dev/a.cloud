const HOLD_MS = 500
const HOLD_STRAYS = 10
const PLAIN_WHILE_HELD = ['user-select', '-webkit-user-select', '-webkit-touch-callout']

const onHold = (element, held) => {
  const over = new AbortController()
  const listen = (name, heard) => element.addEventListener(name, heard, { capture: true, signal: over.signal })
  let kept = []
  let from = null
  let waits = 0
  let swallows = false
  const end = () => {
    clearTimeout(waits)
    if (from === null) return
    from = null
    kept.forEach(([name, value]) => element.style.setProperty(name, value))
    element.removeAttribute('data-held')
  }
  listen('pointerdown', (event) => {
    end()
    swallows = false
    if (!event.isTrusted || !event.isPrimary || event.pointerType === 'mouse') return
    from = event
    kept = PLAIN_WHILE_HELD.map((name) => [name, element.style.getPropertyValue(name)])
    PLAIN_WHILE_HELD.forEach((name) => element.style.setProperty(name, 'none'))
    waits = setTimeout(() => element.setAttribute('data-held', ''), HOLD_MS)
  })
  listen('pointermove', (event) => {
    if (from?.pointerId === event.pointerId && Math.hypot(event.clientX - from.clientX, event.clientY - from.clientY) > HOLD_STRAYS) end()
  })
  listen('pointerup', (event) => {
    const isHeld = event.isTrusted && from?.pointerId === event.pointerId && element.hasAttribute('data-held')
    end()
    if (!isHeld) return
    swallows = true
    focus()
    held(event)
  })
  listen('pointercancel', end)
  listen('touchend', (event) => swallows && event.cancelable && event.preventDefault())
  listen('contextmenu', (event) => {
    if (from === null) return
    event.preventDefault()
    event.stopImmediatePropagation()
  })
  over.signal.addEventListener('abort', end)
  return () => over.abort()
}
