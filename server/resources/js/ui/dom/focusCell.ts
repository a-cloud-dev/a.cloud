function focusIn(place: Element | null | undefined): boolean {
  const field = place?.querySelector<HTMLElement>('input, [data-cell-opener]')
  if (!field) return false
  field.focus()
  if (field instanceof HTMLInputElement) field.select()
  return true
}

function focusMarkInList(mark: HTMLElement, back: boolean): boolean {
  const rows = [...(mark.closest('[data-slot="list"]')?.querySelectorAll('[data-row-mark]') ?? [])].filter((other) => other instanceof HTMLElement && other.dataset.rowMark === mark.dataset.rowMark)
  return focusIn(rows[rows.indexOf(mark) + (back ? -1 : 1)])
}

export function focusCellInColumn(from: HTMLElement, back: boolean): boolean {
  const mark = from.closest<HTMLElement>('[data-row-mark]')
  if (mark) return focusMarkInList(mark, back)
  const cell = from.closest('td')
  const after = (row: Element | null | undefined) => (back ? row?.previousElementSibling : row?.nextElementSibling)
  for (let row = after(cell?.parentElement); cell && row instanceof HTMLTableRowElement; row = after(row)) {
    if (focusIn(row.cells[cell.cellIndex])) return true
  }
  return false
}
