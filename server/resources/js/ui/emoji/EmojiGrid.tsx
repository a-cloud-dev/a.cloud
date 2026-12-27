import { useRef, useState, type KeyboardEvent } from 'react'
import { useLocale, useT } from '@/i18n'
import { COARSE_QUERY } from '../hooks/useMediaQuery'
import { SearchField } from '../kit/SearchField'
import { findSigns } from './findSigns'

const SIDEWAYS: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1 }

function columnsOf(buttons: HTMLElement[]): number {
  const top = buttons[0]?.offsetTop
  const next = buttons.findIndex((one) => one.offsetTop !== top)
  return next < 0 ? buttons.length : next
}

export function EmojiGrid({ onChoose }: { onChoose: (sign: string) => void }) {
  const t = useT()
  const locale = useLocale()
  const [typed, setTyped] = useState('')
  const field = useRef<HTMLInputElement>(null)
  const grid = useRef<HTMLDivElement>(null)
  const signs = findSigns(typed, locale)

  const move = (event: KeyboardEvent) => {
    const buttons = [...(grid.current?.querySelectorAll('button') ?? [])]
    const at = buttons.findIndex((one) => one === document.activeElement)
    if (at < 0) {
      if (event.key !== 'ArrowDown') return
      event.preventDefault()
      return buttons[0]?.focus()
    }
    const columns = columnsOf(buttons)
    const step = SIDEWAYS[event.key] ?? { ArrowDown: columns, ArrowUp: -columns }[event.key]
    if (step === undefined) return
    event.preventDefault()
    if (at + step < 0) return field.current?.focus()
    buttons[Math.min(buttons.length - 1, at + step)]?.focus()
  }

  return (
    <div className="flex flex-col gap-2" onKeyDown={move}>
      <SearchField
        label={t('emoji.find')}
        placeholder={t('emoji.find')}
        value={typed}
        inputRef={field}
        inputProps={{ autoFocus: !window.matchMedia(COARSE_QUERY).matches }}
        onChange={setTyped}
        onClear={() => setTyped('')}
        onSubmit={() => {
          if (signs[0] && typed.trim() !== '') onChoose(signs[0].sign)
        }}
      />
      <div ref={grid} role="group" aria-label={t('emoji.all')} className="scroll-thin grid h-56 auto-rows-min grid-cols-8 overflow-y-auto pointer-coarse:grid-cols-6">
        {signs.map(({ sign, name }, index) => (
          <button key={sign} type="button" title={name} aria-label={name} tabIndex={index === 0 ? 0 : -1} onClick={() => onChoose(sign)} className="flex h-control cursor-pointer items-center justify-center rounded-md text-xl outline-none hover:bg-accent focus-visible:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40 pointer-coarse:h-11">
            {sign}
          </button>
        ))}
        {signs.length === 0 ? <p className="col-span-full p-2 text-sm text-muted-foreground">{t('emoji.none')}</p> : null}
      </div>
    </div>
  )
}
