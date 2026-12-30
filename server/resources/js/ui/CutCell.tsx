import { useState, type MouseEvent } from 'react'
import { Popover } from './Popover'

type Whole = { cell: HTMLElement; label: string; words: string }

const PRESSED_ITSELF = 'button, a, input, textarea, [role=button]'

const isCut = (element: HTMLElement) => element.scrollWidth > element.clientWidth && getComputedStyle(element).textOverflow === 'ellipsis'

export function useCutCells(titles: readonly string[]) {
  const [whole, setWhole] = useState<Whole | null>(null)
  const press = ({ target }: MouseEvent) => {
    if (!(target instanceof Element) || target.closest(PRESSED_ITSELF)) return
    const cell = target.closest('td')
    const cut = cell && [cell, ...cell.querySelectorAll<HTMLElement>('*')].filter(isCut)
    if (!cell || !cut || cut.length === 0) return
    setWhole({ cell, label: titles[Number(cell.dataset.column)] ?? '', words: cell.innerText.trim() })
  }
  const shown = whole ? (
    <Popover target={whole.cell} onOpenChange={() => setWhole(null)} label={whole.label} focus="panel" padding="roomy">
      <p className="max-w-72 text-sm wrap-anywhere whitespace-pre-line">{whole.words}</p>
    </Popover>
  ) : null
  return { press, shown }
}
