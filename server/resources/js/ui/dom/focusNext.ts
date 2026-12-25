const EDITABLE = 'input, textarea, [contenteditable="true"]'

export function focusNextEditable(from: HTMLElement): void {
  const scope = from.closest('[data-slot="page"]') ?? from.ownerDocument.body
  const after = [...scope.querySelectorAll<HTMLElement>(EDITABLE)].find((element) => from.compareDocumentPosition(element) & Node.DOCUMENT_POSITION_FOLLOWING)
  if (after) after.focus()
  else from.blur()
}
