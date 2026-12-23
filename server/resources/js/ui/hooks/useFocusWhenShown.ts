import { useEffect } from 'react'

export function useFocusWhenShown(target: { focus: () => void }) {
  useEffect(() => target.focus(), [target])
}
