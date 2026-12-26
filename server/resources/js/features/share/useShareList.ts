import { useState } from 'react'
import type { ShareView } from '@/types/api'
import { httpApi } from '@/http/client'
import { useAsyncResult } from '@/ui/hooks/useAsyncResult'

export type ShareList = {
  shares: readonly ShareView[]
  loaded: boolean
  add: (share: ShareView) => void
  replace: (share: ShareView) => void
  remove: (shareId: number) => void
}

type Shares = readonly ShareView[]

export function useShareList(nodeId: number): ShareList {
  const loaded = useAsyncResult<Shares | null>(String(nodeId), () => httpApi.shares(nodeId).catch(() => []), null, 0)
  const [changed, setChanged] = useState<Shares | null>(null)
  const change = (update: (list: Shares) => Shares) => setChanged((current) => update(current ?? loaded ?? []))
  return {
    shares: changed ?? loaded ?? [],
    loaded: loaded !== null,
    add: (share) => change((list) => [...list.filter((item) => item.id !== share.id), share]),
    replace: (share) => change((list) => list.map((item) => (item.id === share.id ? share : item))),
    remove: (shareId) => change((list) => list.filter((item) => item.id !== shareId)),
  }
}
