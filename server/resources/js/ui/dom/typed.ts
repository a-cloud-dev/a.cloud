import { isField } from './writing'

const typed = new Set<HTMLElement>()

const isHere = (field: HTMLElement): boolean => field.isConnected

const wordsIn = (field: HTMLElement): string => (field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement ? field.value : (field.textContent ?? ''))

export const holdsTyped = (): boolean => [...typed].some((field) => isHere(field) && wordsIn(field) !== '')

export function watchTyped(): () => void {
  const note = ({ target }: Event) => {
    if (!isField(target)) return
    typed.forEach((field) => isHere(field) || typed.delete(field))
    typed.add(target)
  }
  document.addEventListener('input', note, true)
  return () => {
    document.removeEventListener('input', note, true)
    typed.clear()
  }
}
