import type { BeginValues, BeginWanted } from '@a-cloud/ui/begin'
import { begin, byKind, offers, type Giving, type Offered } from '@/features/beginning'
import { begins } from '@/features/beginning/light'
import { httpApi } from '@/http/client'
import { useStore } from '@/store'
import { placeNow } from '@/ui/dom/address'
import { isPluginIcon, type PluginIconName } from '@/ui/pluginIcons'
import { wouldLose } from './leaving.tsx'
import type { Session } from './session.ts'

export type BeginEntry = { id: string; label: string; icon: PluginIconName | undefined; run: () => void; app: string | undefined }

const hasOpenFile = (session: Session): boolean => [...session.state().tree.nodes.values()].some(({ type }) => type === 'FileBar')

function givingOf(session: Session): Giving {
  const { id, name, logo, icon } = session.plugin
  return {
    from: { app: id, name, logo, icon, address: placeNow() },
    needsTab: () => hasOpenFile(session) || wouldLose(session),
    file: (node) => httpApi.givenFile(id, node),
  }
}

export type Beginning = {
  offers: (wanted: BeginWanted) => Offered[]
  run: (offered: readonly Offered[], given: BeginValues) => void
  entries: (id: string, wanted: BeginWanted) => BeginEntry[]
}

export function useBegin(session: Session): Beginning {
  useStore(begins)
  const offered = (wanted: BeginWanted) => offers(wanted, session.plugin.id)
  const run = (fitting: readonly Offered[], given: BeginValues) => begin(fitting, given, givingOf(session))
  return {
    offers: offered,
    run,
    entries: (id, wanted) =>
      byKind(offered(wanted)).flatMap((kind) => {
        const offer = kind[0]?.offer
        return offer ? [{ id: `${id}:${offer.what}`, label: offer.name, icon: isPluginIcon(offer.icon) ? offer.icon : undefined, run: () => run(kind, wanted.with), app: kind.length === 1 ? kind[0]?.app.name : undefined }] : []
      }),
  }
}
