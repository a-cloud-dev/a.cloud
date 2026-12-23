export type FailedVisit = 'page' | 'forbidden' | 'failed'

export function failedVisit(status: number, headers: Record<string, unknown>): FailedVisit {
  if (status === 404 && headers['x-inertia'] !== undefined) return 'page'
  return status === 403 ? 'forbidden' : 'failed'
}
