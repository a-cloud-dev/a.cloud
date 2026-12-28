export function focusCellInColumn(from: HTMLElement, back: boolean): boolean {
  const cell = from.closest('td')
  const after = (row: Element | null | undefined) => (back ? row?.previousElementSibling : row?.nextElementSibling)
  for (let row = after(cell?.parentElement); cell && row instanceof HTMLTableRowElement; row = after(row)) {
    const field = row.cells[cell.cellIndex]?.querySelector<HTMLElement>('input, [data-cell-opener]')
    if (!field) continue
    field.focus()
    if (field instanceof HTMLInputElement) field.select()
    return true
  }
  return false
}
