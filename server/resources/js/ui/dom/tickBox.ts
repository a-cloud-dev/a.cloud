import { createPart } from './createPart'

export function tickBox(done: boolean, disabled: boolean, label: string, onTick: () => void): HTMLElement {
  const holder = createPart('span')
  holder.className = 'relative'
  const box = holder.appendChild(createPart('input'))
  box.setAttribute('type', 'checkbox')
  box.toggleAttribute('checked', done)
  box.toggleAttribute('disabled', disabled)
  box.className = 'absolute -left-5 top-[3px] m-0 size-3 cursor-pointer appearance-none rounded-sm bg-transparent outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-default'
  box.setAttribute('aria-label', label)
  box.addEventListener('change', onTick)
  return holder
}

export function syncTickBoxes(root: HTMLElement) {
  for (const box of root.querySelectorAll<HTMLInputElement>('[data-check] input[type="checkbox"]')) {
    box.checked = box.closest<HTMLElement>('[data-check]')?.dataset.check === 'done'
  }
}
