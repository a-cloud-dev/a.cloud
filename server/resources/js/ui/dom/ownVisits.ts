let isOwn = false

export const isOwnVisit = (): boolean => isOwn

export function asOwnVisit(start: () => void): void {
  isOwn = true
  try {
    start()
  } finally {
    isOwn = false
  }
}
