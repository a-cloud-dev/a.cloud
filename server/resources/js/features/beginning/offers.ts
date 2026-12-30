import type { BeginValues, BeginWanted } from '@a-cloud/ui/begin'
import type { BeginApp, BeginOffer, Begins } from '@/types/api'
import { meetsNeeds, nodesOf, takesAny, takesFiles } from './given'

export type Offered = { app: Pick<BeginApp, 'id' | 'name' | 'logo'>; offer: BeginOffer }

type Choice = { kind: 'none' } | { kind: 'one'; offered: Offered } | { kind: 'ask'; offered: readonly Offered[] }

const holdsFiles = (values: BeginValues): boolean => Object.values(values).some((one) => nodesOf(one).length > 0)

export function offersFor(begins: Begins | undefined, wanted: BeginWanted, from: string | null): Offered[] {
  const isFit = (offer: BeginOffer) => {
    if (!meetsNeeds(offer, wanted.with)) return false
    if (wanted.what !== undefined) return offer.what === wanted.what
    return takesAny(offer, wanted.with) && (!holdsFiles(wanted.with) || takesFiles(offer))
  }
  return (begins?.apps ?? []).filter(({ id }) => id !== from).flatMap(({ offers, ...app }) => offers.filter(isFit).map((offer) => ({ app, offer })))
}

export function chosen(begins: Begins | undefined, offered: readonly Offered[]): Choice {
  const [first] = offered
  if (!first) return { kind: 'none' }
  if (offered.length === 1) return { kind: 'one', offered: first }
  const isOneKind = offered.every(({ offer }) => offer.what === first.offer.what)
  const preferred = isOneKind ? offered.find(({ app }) => app.id === begins?.defaults[first.offer.what]) : undefined
  return preferred ? { kind: 'one', offered: preferred } : { kind: 'ask', offered }
}

export function byKind(offered: readonly Offered[]): Offered[][] {
  const kinds = [...new Set(offered.map(({ offer }) => offer.what))]
  return kinds.map((what) => offered.filter(({ offer }) => offer.what === what))
}
