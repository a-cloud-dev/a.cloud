import { useState } from 'react'

export function useCreated<T>(create: () => T): T {
  const [created] = useState(create)
  return created
}
