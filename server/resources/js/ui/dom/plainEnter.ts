import type { KeyboardEvent } from 'react'

export const isPlainEnter = (event: KeyboardEvent): boolean => event.key === 'Enter' && !event.metaKey && !event.ctrlKey && !event.nativeEvent.isComposing && !event.defaultPrevented
