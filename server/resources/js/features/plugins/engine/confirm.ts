export type Pending = { title: string; description: string; confirmLabel: string; run: () => void }

export type Ask = (pending: Pending) => void
