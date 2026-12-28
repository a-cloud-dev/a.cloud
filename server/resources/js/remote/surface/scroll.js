const SCROLL_AGAIN_MS = 200
const SCROLL_REST_MS = 150
const SCROLL_DOWN = 2

const tellScrolling = (tellShell) => {
  const known = new WeakMap()
  let away = false
  let toldAt = -Infinity
  let rest
  const say = (next) => {
    if (next === away && performance.now() - toldAt < SCROLL_AGAIN_MS) return
    away = next
    toldAt = performance.now()
    tellShell({ t: 'scrolled', away })
  }
  const read = ({ target }) => {
    const box = target === document ? document.scrollingElement : target
    if (!(box instanceof Element)) return
    const { scrollTop } = box
    const before = known.get(box) ?? scrollTop
    known.set(box, scrollTop)
    clearTimeout(rest)
    if (scrollTop < before) say(false)
    else if (scrollTop > before + SCROLL_DOWN) say(true)
    if (scrollTop + box.clientHeight >= box.scrollHeight - 1) rest = setTimeout(() => say(false), SCROLL_REST_MS)
  }
  addEventListener('scroll', read, { capture: true, passive: true })
}
