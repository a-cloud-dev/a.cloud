const EDGE_PX = 1

function hasRoom(element: Element, deltaY: number): boolean {
  const { scrollTop, scrollHeight, clientHeight } = element
  return deltaY > 0 ? scrollTop + clientHeight < scrollHeight - EDGE_PX : scrollTop > EDGE_PX
}

function scrolls(element: Element): boolean {
  const { overflowY } = getComputedStyle(element)
  return element === document.scrollingElement ? overflowY !== 'hidden' && overflowY !== 'clip' : overflowY === 'auto' || overflowY === 'scroll'
}

export function canScroll(target: EventTarget | null, deltaY: number): boolean {
  for (let element = target instanceof Element ? target : null; element; element = element.parentElement) {
    if (scrolls(element) && hasRoom(element, deltaY)) return true
  }
  return false
}
