import { createContext } from 'react'

type Body = { text: number | null; tools: { at: HTMLElement | null } | undefined }

export const Away = createContext(false)

export const WindowBody = createContext<Body>({ text: null, tools: undefined })

export const WindowFoot = createContext<{ rowsAt: HTMLElement | null } | null>(null)
