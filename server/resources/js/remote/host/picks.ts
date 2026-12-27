import { chooseFiles } from '@/ui/dom/chooseFiles'
import type { Uploaded } from '@/ui/useFieldUploads'
import { createStore } from '@/store'

type Asked = { node: number; label: string; tell: (files: Uploaded[]) => void; accept?: string; multiple?: boolean }
export type Pick = Asked & { key: number; files: readonly File[] }

export function createPicks() {
  const { get, set, subscribe } = createStore<readonly Pick[]>([])
  let count = 0
  return {
    get,
    subscribe,
    ask: (asked: Asked): void =>
      chooseFiles(asked, (files) => {
        count += 1
        set([...get(), { ...asked, key: count, files }])
      }),
    drop: (key: number): void => set(get().filter((pick) => pick.key !== key)),
  }
}
