import { later } from '../timers'

const SETTLE_MS = 300

function voice(): HTMLElement {
  const element = document.createElement('div')
  element.dataset.slot = 'page-said'
  element.setAttribute('aria-live', 'polite')
  element.className = 'sr-only'
  return document.body.appendChild(element)
}

const nameOf = (): string => {
  const [title, heading] = [document.title, document.querySelector('h1')?.textContent ?? '']
  if (heading.includes(title)) return heading
  return title.includes(heading) ? title : `${title}, ${heading}`
}

export function sayPages(): () => void {
  const spoken = voice()
  let last = ''
  let forget = () => {}
  const say = () => {
    const name = nameOf()
    if (name === last) return
    if (last !== '') spoken.textContent = name
    last = name
  }
  const arrived = () => {
    forget()
    forget = later(say, SETTLE_MS)
  }
  document.addEventListener('inertia:navigate', arrived)
  return () => {
    forget()
    document.removeEventListener('inertia:navigate', arrived)
    spoken.remove()
  }
}
