type Wanted = { accept?: string; multiple?: boolean }

let last: HTMLInputElement | null = null

export function chooseFiles({ accept = '', multiple = false }: Wanted, onFiles: (files: File[]) => void): void {
  last?.remove()
  const input = document.createElement('input')
  last = input
  Object.assign(input, { type: 'file', accept, multiple, hidden: true, tabIndex: -1 })
  input.addEventListener('change', () => {
    const files = [...(input.files ?? [])]
    input.remove()
    if (files.length > 0) onFiles(files)
  })
  input.addEventListener('cancel', () => input.remove())
  document.body.append(input)
  input.click()
}
