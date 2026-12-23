import { router } from '@inertiajs/react'
import type { StoreChoice, StoreOfferView } from '@/types/api'

export type Picks = Readonly<Record<string, string>>

export function chosen(offer: StoreOfferView, picks: Picks): StoreChoice[] {
  return offer.choices.flatMap(({ interface: wanted }) => {
    const provider = picks[wanted]
    return provider ? [{ interface: wanted, provider }] : []
  })
}

export function isReady(offer: StoreOfferView, picks: Picks): boolean {
  return offer.blocked === null && offer.choices.every((choice) => !choice.required || Boolean(picks[choice.interface]))
}

export function install(id: string, offer: StoreOfferView, picks: Picks, onConflict: () => void, onRefused: (errors: Record<string, string>) => void) {
  router.post(
    `/store/apps/${encodeURIComponent(id)}/install`,
    {
      registryId: offer.registryId,
      sha256: offer.sha256,
      expectedRevision: offer.revision,
      permissions: offer.permissions.map((view) => view.permission),
      connections: offer.connections.map((view) => view.edge),
      choices: chosen(offer, picks),
      subscriptions: offer.subscriptions.filter((view) => view.isAvailable).map((view) => view.subscription),
      turnOn: offer.turnsOn,
    },
    {
      preserveState: true,
      preserveScroll: true,
      onStart: () => onRefused({}),
      onError: onRefused,
      onHttpException: (response) => {
        if (response.status !== 409) return true
        onConflict()
        router.reload()
        return false
      },
    },
  )
}
