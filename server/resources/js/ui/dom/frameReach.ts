import { isOutside } from '@a-cloud/ui/outside'
import { later } from '../timers'
import { giveFocus } from './returnFocus'

const TYPED = 'input, textarea, select, [contenteditable="true"]'
const SCOPE = '[role="dialog"], [data-slot="page"]'
const LAYERS = '[role="dialog"]:not([data-slot="dock-window"]), [role="menu"], [data-slot="popover-content"]'
const SETTLING_MS = 250
const TRIES = 3
const SAVING_MS = 60_000

let acted = 0
let moved = 0
let order = 0
let typed = 0

const isTyped = (target: EventTarget | null): boolean => target instanceof Element && target.matches(TYPED)

if (typeof document !== 'undefined') {
  document.addEventListener('focusin', (event) => void (isTyped(event.target) && (moved = ++order)), true)
  document.addEventListener('input', () => void (typed = ++order), true)
  document.addEventListener('click', (event) => void (!isTyped(event.target) && (acted = ++order)), true)
  document.addEventListener(
    'keydown',
    (event) => void ((event.key === 'Enter' || event.key === 'Escape' || event.metaKey || event.ctrlKey) && (acted = ++order)),
    true,
  )
}

const opened = (): Element[] => [...document.querySelectorAll('[role="dialog"]:not([data-slot="dock-window"]), [role="menu"]')]

export function isInFront(frame: Element): boolean {
  if (!frame.isConnected || frame.closest('[inert], [aria-hidden="true"], [data-away]')) return false
  return [...document.querySelectorAll('[role="dialog"]:not([data-slot="dock-window"])')].every((dialog) => dialog.contains(frame))
}

function takeFocus(frame: HTMLIFrameElement, automatic = false): boolean {
  const active = document.activeElement
  if (!isInFront(frame)) return false
  if (isTyped(active) && (moved > acted || !frame.closest(SCOPE)?.contains(active))) return false
  if (automatic && frame.contentWindow) {
    frame.contentWindow.focus()
    return document.activeElement === frame
  }
  giveFocus(frame)
  return true
}

export function focusFrame(frame: HTMLIFrameElement, focused: () => void, tries = TRIES, over = opened()): void {
  if (opened().some((layer) => !over.includes(layer))) return
  if (takeFocus(frame)) focused()
  else if (tries > 0) later(() => focusFrame(frame, focused, tries - 1, over), SETTLING_MS)
}

const isTakenElsewhere = (frame: Element): boolean =>
  (isTyped(document.activeElement) && typed > acted) || [...document.querySelectorAll(LAYERS)].some((layer) => !layer.contains(frame))

export function offerFocus(frame: HTMLIFrameElement, focused: () => void, tries = TRIES): void {
  if (!isTakenElsewhere(frame) && takeFocus(frame, true)) focused()
  else if (tries > 0) later(() => offerFocus(frame, focused, tries - 1), SETTLING_MS)
}

export const wasClickedIn = (frame: Element): boolean =>
  navigator.userActivation?.isActive === true && document.activeElement === frame && isInFront(frame)

const FOCUS_ARRIVES_MS = 50

export function whenClickedIn(frame: Element, tries = TRIES): Promise<boolean> {
  if (wasClickedIn(frame)) return Promise.resolve(true)
  if (tries === 0 || !isInFront(frame)) return Promise.resolve(false)
  return new Promise((resolve) => later(() => resolve(whenClickedIn(frame, tries - 1)), FOCUS_ARRIVES_MS))
}

function follow(href: string, set: (link: HTMLAnchorElement) => void): void {
  const link = document.createElement('a')
  link.href = href
  link.rel = 'noopener noreferrer'
  set(link)
  link.click()
}

export function openOutside(address: string): void {
  if (!isOutside(address)) throw new Error('only https, mailto, tel and sms addresses are opened')
  follow(address, (link) => {
    if (address.toLowerCase().startsWith('https:')) link.target = '_blank'
  })
}

export const saveToDevice = (url: string): void => follow(url, (link) => (link.download = ''))

export function saveBytes(bytes: Blob, name: string): void {
  const url = URL.createObjectURL(new Blob([bytes], { type: 'application/octet-stream' }))
  follow(url, (link) => (link.download = name))
  later(() => URL.revokeObjectURL(url), SAVING_MS)
}
