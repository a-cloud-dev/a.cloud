import type { PropsOf } from '@a-cloud/ui/contract'
import type { Json } from '@a-cloud/ui/protocol'
import type { Session } from './session.ts'

type Found = NonNullable<PropsOf<'RichText'>['found']>
export type Kind = Found['kind']
type Hits = Found['hits']

const QUERY_LENGTH = 500

type Pages = NonNullable<PropsOf<'RichText'>['pages']>['hits']
type Ask<Hit> = { event: string; detail: Json; read: (props: PropsOf<'RichText'>) => readonly Hit[] | undefined }

function asking(session: Session, id: number) {
  let abandon = (): void => undefined
  return <Hit,>({ event, detail, read }: Ask<Hit>): Promise<readonly Hit[]> => {
    abandon()
    return new Promise((resolve) => {
      let unsubscribe = (): void => undefined
      const answer = (hits: readonly Hit[]) => {
        unsubscribe()
        abandon = (): void => undefined
        resolve(hits)
      }
      const look = () => {
        const node = session.node(id)
        const hits = node?.type === 'RichText' ? read(node.props) : undefined
        if (hits) answer(hits)
      }
      abandon = () => answer([])
      const stop = session.subscribe(look)
      unsubscribe = () => void stop()
      session.emit(id, event, detail)
      look()
    })
  }
}

export function createSearch(session: Session, id: number) {
  const ask = asking(session, id)
  return (kind: Kind, query: string): Promise<Hits[number][]> => {
    const asked = query.slice(0, QUERY_LENGTH)
    return ask<Hits[number]>({ event: 'search', detail: { kind, query: asked }, read: ({ found }) => (found?.kind === kind && found.query === asked ? found.hits : undefined) }).then((hits) => [...hits])
  }
}

export function createPageSearch(session: Session, id: number) {
  const ask = asking(session, id)
  return (query: string): Promise<Pages> => {
    const asked = query.slice(0, QUERY_LENGTH)
    return ask<Pages[number]>({ event: 'pagesearch', detail: asked, read: ({ pages }) => (pages?.query === asked ? pages.hits : undefined) }).then((hits) => [...hits])
  }
}
