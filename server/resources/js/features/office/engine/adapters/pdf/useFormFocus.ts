import { useState } from 'react'
import { nextWidget, type NamedWidget } from './formWidgets'

export function useFormFocus(stops: readonly NamedWidget[]) {
  const [wantedField, setWantedField] = useState<NamedWidget | null>(null)
  const [focusedFieldPage, setFocusedFieldPage] = useState<number | null>(null)
  return {
    wantedField,
    focusedFieldPage,
    moveField: (entry: NamedWidget, direction: 1 | -1) => {
      const next = nextWidget(stops, entry, direction)
      if (!next) return false
      setWantedField(next)
      return true
    },
    fieldFocused: (page: number | null) => {
      setFocusedFieldPage(page)
      if (page !== null) setWantedField(null)
    },
  }
}
