import { useState } from 'react'

export type FocusRegistry = {
  register: (key: string, element: HTMLElement | null) => (() => void) | undefined
  focus: (key: string) => void
  follow: (key: string) => void
}

function createFocusRegistry(): FocusRegistry {
  const elements = new Map<string, HTMLElement>()
  let following: string | null = null
  return {
    register: (key, element) => {
      if (!element) return undefined
      elements.set(key, element)
      if (following === key && document.activeElement === document.body) {
        following = null
        element.focus()
      }
      return () => {
        if (elements.get(key) === element) elements.delete(key)
      }
    },
    focus: (key) => elements.get(key)?.focus(),
    follow: (key) => {
      following = key
    },
  }
}

export function useFocusRegistry(): FocusRegistry {
  return useState(createFocusRegistry)[0]
}
