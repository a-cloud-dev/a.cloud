import { router } from '@inertiajs/react'
import type { BeginValues, BeginWanted } from '@a-cloud/ui/begin'
import type { Begins, FileEntry } from '@/types/api'
import { createStore } from '@/store'
import { tNow } from '@/i18n'
import { isPressedNow } from '@/ui/dom/realInput'
import { notifyError } from '@/ui/dom/snackbar'
import { pageOf } from '@/remote/host/path'
import { carry, openTab, type Carried, type Giver } from '@/remote/host/carried'
import { fitted, refOf, shownFile } from './given'
import { chosen, offersFor, type Offered } from './offers'

type Named = Pick<FileEntry, 'name' | 'size' | 'mime'>
export type Giving = { from: Giver; needsTab: () => boolean; file: (node: number) => Promise<Named> }
type Asked = { offered: readonly Offered[]; given: BeginValues; giving: Giving }

export const begins = createStore<Begins | undefined>(undefined)
export const asked = createStore<Asked | null>(null)

const TOO_MUCH = { people: 'begin.tooMuch.people', files: 'begin.tooMuch.files', size: 'begin.tooMuch.size' } as const

async function carriedOf({ app, offer }: Offered, found: Exclude<ReturnType<typeof fitted>, { tooMuch: unknown }>, { from, file }: Giving): Promise<Carried> {
  const entries = await Promise.all(found.nodes.map(file))
  const files = entries.map((entry, index) => shownFile(refOf(index), entry))
  const nodes = Object.fromEntries(files.map(({ id }, index) => [id, found.nodes[index] ?? 0]))
  const values = found.field === undefined || files.length === 0 ? found.values : { ...found.values, [found.field]: files }
  return { app: app.id, message: { what: offer.what, values }, nodes, from, isTab: false }
}

export function open(offered: Offered, given: BeginValues, giving: Giving): void {
  const { app, offer } = offered
  const address = pageOf(app.id, offer.path)
  const found = fitted(offer, given, (to) => (giving.from.app === null ? null : pageOf(giving.from.app, to)))
  if ('tooMuch' in found) return notifyError(tNow(TOO_MUCH[found.tooMuch]))
  if (address === null) return notifyError(tNow('error.generic'))
  const prepared = carriedOf(offered, found, giving).catch(() => {
    notifyError(tNow('plugin.file.gone'))
    return null
  })
  if (giving.needsTab() && openTab(address, prepared)) return
  void prepared.then((carried) => {
    if (!carried) return
    carry(carried, address)
    router.visit(address)
  })
}

export function begin(offered: readonly Offered[], given: BeginValues, giving: Giving): void {
  if (!isPressedNow()) return
  const choice = chosen(begins.get(), offered)
  if (choice.kind === 'one') open(choice.offered, given, giving)
  if (choice.kind === 'ask') asked.set({ offered: choice.offered, given, giving })
}

export const offers = (wanted: BeginWanted, from: string | null): Offered[] => offersFor(begins.get(), wanted, from)

export const keepDefault = (what: string, app: string | null, done: () => void = () => undefined): void =>
  router.put('/account/begins', { what, app }, { preserveScroll: true, preserveState: true, onFinish: done })
