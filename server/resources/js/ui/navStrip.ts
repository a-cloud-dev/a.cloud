import { createContext } from 'react'

export const InStrip = createContext(false)

export const NavWords = createContext({ unread: (label: string) => `${label}, new`, more: 'More' })
