import * as v from 'valibot'
import { contract, type PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { Graph } from '@/ui/graph/Graph'
import type { Session } from './session.ts'
import { useMoves } from './useMoves.ts'

type Props = { session: Session; id: number; props: PropsOf<'Graph'>; events: readonly string[] }

export default function RemoteGraph({ session, id, props, events }: Props) {
  const t = useT()
  const order = () => {
    const held = session.node(id)
    return JSON.stringify(held?.type === 'Graph' ? held.props.nodes.map((node) => [node.id, node.x, node.y]) : [])
  }
  const [sent, move] = useMoves(session, id, `graph:${id}`, order)
  const moves = new Map(sent.filter((detail) => v.is(contract.Graph.events.move, detail)).map((detail) => [detail.id, detail]))
  const listens = (name: string) => events.includes(name)

  return (
    <Graph
      label={props.label}
      nodes={props.nodes.map((node) => ({ ...node, ...moves.get(node.id) }))}
      edges={props.edges}
      empty={props.empty}
      texts={{
        help: t('plugin.graph.help'),
        add: t('plugin.graph.add'),
        zoomIn: t('plugin.graph.zoomIn'),
        zoomOut: t('plugin.graph.zoomOut'),
        fit: t('plugin.graph.fit'),
        unlink: (from, to) => t('plugin.graph.unlink', { from, to }),
        linking: (from, to) => t('plugin.graph.linking', { from, to }),
        moves: (label, to) => t('plugin.graph.moves', { label, to }),
        to: (to) => t('plugin.graph.to', { to }),
        none: t('plugin.graph.none'),
      }}
      onMove={listens('move') ? (node, place) => move({ id: node, ...place }) : undefined}
      onConnect={listens('connect') ? (from, to) => void session.emit(id, 'connect', { from, to }) : undefined}
      onDisconnect={listens('disconnect') ? (from, to) => void session.emit(id, 'disconnect', { from, to }) : undefined}
      onOpen={listens('open') ? (node) => void session.emit(id, 'open', node) : undefined}
      onAdd={listens('add') ? (place) => void session.emit(id, 'add', place) : undefined}
    />
  )
}
