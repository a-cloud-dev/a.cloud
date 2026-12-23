import { useEffect } from 'react'
import type { NavMode } from './appBar'
import { useStoredValue, writeStored } from './useStoredValue'

const MODES: readonly NavMode[] = ['side', 'strip', 'none', 'bare']

export function useNavMode(remember: string | null, told: NavMode | undefined): NavMode {
  const key = `nav:${remember ?? ''}`
  const stored = useStoredValue(key, 'side')
  useEffect(() => {
    if (remember !== null && told !== undefined) writeStored(key, told)
  }, [remember, key, told])
  if (remember === null) return 'side'
  return told ?? MODES.find((mode) => mode === stored) ?? 'side'
}
