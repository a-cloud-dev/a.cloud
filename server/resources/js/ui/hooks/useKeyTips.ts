import { useEffect, useState, type RefObject } from 'react'
import { frame } from '../timers'
import { tipCodes } from '../ribbon/tipCodes'

export type KeyTip = { code: string; left: number; top: number }
type Found = KeyTip & { target: HTMLElement }
type Level = 'tabs' | 'panel'

const AT = { tabs: '[data-ribbon-tabs] [data-tip]', panel: '[data-ribbon-panel] [data-tip]' }

function collect(root: HTMLElement, level: Level): Found[] {
  const targets = [...root.querySelectorAll<HTMLElement>(AT[level])].filter((target) => target.getClientRects().length > 0)
  const codes = tipCodes(targets.map((target) => target.dataset.tip ?? ''))
  return targets.map((target, index) => {
    const box = target.getBoundingClientRect()
    return { target, code: codes[index] ?? '', left: box.left + Math.min(box.width / 2, 16), top: box.bottom - 6 }
  })
}

function press(target: HTMLElement): void {
  const control = target.matches('button, input') ? target : target.querySelector<HTMLElement>('input, button')
  if (control instanceof HTMLInputElement) control.focus()
  else control?.click()
}

export function useKeyTips(rootRef: RefObject<HTMLElement | null>): readonly KeyTip[] {
  const [shown, setShown] = useState<{ tips: Found[]; typed: string } | null>(null)
  useEffect(() => {
    let alone = false
    const show = (level: Level) => setShown(rootRef.current ? { tips: collect(rootRef.current, level), typed: '' } : null)
    const down = (event: KeyboardEvent) => {
      alone = event.key === 'Alt' && !event.repeat && !event.ctrlKey && !event.shiftKey
      if (!shown || event.key === 'Alt') return
      event.preventDefault()
      event.stopImmediatePropagation()
      const code = shown.typed + event.key.toUpperCase()
      const hit = shown.tips.find((tip) => tip.code === code)
      if (!hit) return setShown(event.key.length === 1 && shown.tips.some((tip) => tip.code.startsWith(code)) ? { ...shown, typed: code } : null)
      press(hit.target)
      if (hit.target.getAttribute('role') === 'tab') frame(() => show('panel'))
      else setShown(null)
    }
    const up = (event: KeyboardEvent) => {
      if (event.key !== 'Alt' || !alone) return
      event.preventDefault()
      if (shown) setShown(null)
      else show('tabs')
    }
    const stop = () => {
      alone = false
      setShown(null)
    }
    addEventListener('keydown', down, true)
    addEventListener('keyup', up, true)
    addEventListener('pointerdown', stop, true)
    return () => {
      removeEventListener('keydown', down, true)
      removeEventListener('keyup', up, true)
      removeEventListener('pointerdown', stop, true)
    }
  }, [rootRef, shown])
  return (shown?.tips ?? []).filter((tip) => tip.code.startsWith(shown?.typed ?? ''))
}
