import { useStoredValue, writeStored } from '@/ui/hooks/useStoredValue'

const OPEN_KEY = 'acloud.assistant.open'

export function useAssistantOpen(): boolean {
  return useStoredValue(OPEN_KEY, '') === 'yes'
}

export function setAssistantOpen(open: boolean): void {
  writeStored(OPEN_KEY, open ? 'yes' : '')
}
