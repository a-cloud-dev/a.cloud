import type { PropsOf } from '@a-cloud/ui/contract'
import type { Session } from './session.ts'

type Found = NonNullable<PropsOf<'RichText'>['found']>
export type Kind = Found['kind']
type Hits = Found['hits']

const QUERY_LENGTH = 500

export function createSearch(session: Session, id: number) {
  let abandon = (): void => undefined
  return (kind: Kind, query: string): Promise<Hits> => {
    abandon()
    const asked = query.slice(0, QUERY_LENGTH)
    return new Promise((resolve) => {
      let unsubscribe = (): void => undefined
      const answer = (hits: Hits) => {
        unsubscribe()
        abandon = (): void => undefined
        resolve(hits)
      }
      const read = () => {
        const node = session.node(id)
        const found = node?.type === 'RichText' ? node.props.found : undefined
        if (found?.kind === kind && found.query === asked) answer(found.hits)
      }
      abandon = () => answer([])
      const stop = session.subscribe(read)
      unsubscribe = () => void stop()
      session.emit(id, 'search', { kind, query: asked })
      read()
    })
  }
}
