import { act } from 'react'
import { draw, typeIn } from './testing.dom.tsx'

export const anna = { id: 'c-1', title: 'Anna Berg', description: 'anna@example.com' }
export const andre = { id: 'c-2', title: 'André Sommer', description: 'andre@example.com' }
export const ole = { id: 'c-3', title: 'Ole', description: 'ole@example.com' }
export const EVENTS = ['change', 'search']

export const field = async (props: object = {}) => {
  const view = await draw([[2, 'PeopleField', { label: 'Guests', value: [], ...props }, EVENTS, []]])
  const input = () => view.container.querySelector<HTMLInputElement>('input[role="combobox"]')
  const key = async (name: string, more: KeyboardEventInit = {}) => {
    const event = new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true, ...more })
    await act(async () => void document.activeElement?.dispatchEvent(event))
    return event
  }
  const write = (text: string) => typeIn(input(), text)
  const changes = () => view.sent.filter(([name]) => name === 'change').map(([, detail]) => detail)
  const chips = () => [...view.container.querySelectorAll<HTMLElement>('[data-chip]')]
  const options = () => [...document.querySelectorAll('[role="option"]')]
  return { ...view, input, key, write, changes, chips, options }
}
