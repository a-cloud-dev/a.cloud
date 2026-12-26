export type FailedVisit = 'page' | 'signedOut' | 'forbidden' | 'failed'

export function failedVisit(status: number, headers: Record<string, unknown>): FailedVisit {
  if (status === 404 && headers['x-inertia'] !== undefined) return 'page'
  if (status === 401) return 'signedOut'
  return status === 403 ? 'forbidden' : 'failed'
}
