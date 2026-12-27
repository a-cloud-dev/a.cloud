import { useLayoutEffect, useRef, useState } from 'react'
import { isField } from '@/ui/dom/writing'
import { every } from '@/ui/timers'
import type { Session } from './session.ts'

const SETTLES_MS = 1500
const LOOK_EVERY_MS = 50
const ACTS = ['wheel', 'pointerdown', 'keydown']

type Field = HTMLInputElement | HTMLTextAreaElement
type Written = { name: string; at: number; field: Field }
type Place = { left: number; top: number }

const isText = (target: EventTarget | null): target is Field =>
  isField(target) && (target instanceof HTMLTextAreaElement || (target instanceof HTMLInputElement && target.type !== 'password'))

const nameOf = (field: Field): string => field.getAttribute('aria-label') ?? field.labels?.[0]?.textContent ?? field.placeholder

const namesakes = (name: string): Field[] => [...document.querySelectorAll('input, textarea')].filter(isText).filter((field) => nameOf(field) === name)

function pathOf(element: Element): string {
  const parent = element.parentElement
  return parent ? `${pathOf(parent)}.${[...parent.children].indexOf(element)}` : ''
}

const elementAt = (path: string): Element | undefined =>
  path
    .split('.')
    .slice(1)
    .reduce<Element | undefined>((element, at) => element?.children[Number(at)], document.documentElement)

function write(field: Field, value: string): void {
  const type = field instanceof HTMLTextAreaElement ? HTMLTextAreaElement : HTMLInputElement
  Object.getOwnPropertyDescriptor(type.prototype, 'value')?.set?.call(field, value)
  field.dispatchEvent(new Event('input', { bubbles: true }))
}

function createStanding() {
  const places = new Map<string, Place>()
  const written = new Map<string, Written>()
  const entered = new WeakSet<Field>()
  let address = location.href
  let isReturning = false

  const forgetElsewhere = () => {
    if (address === location.href) return
    address = location.href
    places.clear()
    written.clear()
  }
  const scrolled = ({ target }: Event) => {
    forgetElsewhere()
    const element = target instanceof Document ? target.scrollingElement : target
    if (!isReturning && element instanceof Element) places.set(pathOf(element), { left: element.scrollLeft, top: element.scrollTop })
  }
  const typed = ({ target }: Event) => {
    if (!isText(target)) return
    forgetElsewhere()
    const name = nameOf(target)
    const at = namesakes(name).indexOf(target)
    written.set(`${at} ${name}`, { name, at, field: target })
  }

  const giveWords = () => {
    for (const { name, at, field } of [...written.values()]) {
      const now = field.isConnected ? undefined : namesakes(name)[at]
      if (!now || now.value === field.value) continue
      if (entered.has(now)) write(now, field.value)
      else {
        entered.add(now)
        now.dispatchEvent(new FocusEvent('focusin', { bubbles: true }))
      }
    }
  }
  const givePlaces = () => {
    for (const [path, { left, top }] of places) elementAt(path)?.scrollTo({ left, top, behavior: 'instant' })
  }

  return {
    watch: () => {
      document.addEventListener('scroll', scrolled, true)
      document.addEventListener('input', typed, true)
      return () => {
        document.removeEventListener('scroll', scrolled, true)
        document.removeEventListener('input', typed, true)
      }
    },
    comeBack: (isThere: () => boolean) => {
      forgetElsewhere()
      isReturning = true
      let since: number | null = null
      const over = () => {
        stop()
        ACTS.forEach((act) => document.removeEventListener(act, over, true))
        isReturning = false
      }
      const stop = every(() => {
        if (!isThere()) return
        if (since === null) ACTS.forEach((act) => document.addEventListener(act, over, true))
        since ??= performance.now()
        giveWords()
        givePlaces()
        if (performance.now() - since > SETTLES_MS) over()
      }, LOOK_EVERY_MS)
      return over
    },
  }
}

export default function Standing({ session }: { session: Session }) {
  const [standing] = useState(createStanding)
  const last = useRef(session)
  useLayoutEffect(() => standing.watch(), [standing])
  useLayoutEffect(() => {
    if (last.current === session) return
    last.current = session
    return standing.comeBack(() => session.state().tree.roots.length > 0)
  }, [standing, session])
  return null
}
