import * as v from 'valibot'
import { contract } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { Graph } from '@/ui/graph/Graph'
import { sends, useMoved, type PartProps } from './part.ts'

export default function RemoteGraph({ session, node }: PartProps<'Graph'>) {
  const t = useT()
  const { props } = node
  const on = sends(session, node)
  const [nodes, move] = useMoved<typeof node, (typeof node.props.nodes)[number]>(session, node, {
    items: (held) => held.props.nodes,
    order: ({ id, x, y }) => [id, x, y],
    apply: (held, detail) => (v.is(contract.Graph.events.move, detail) ? held.map((one) => (one.id === detail.id ? { ...one, ...detail } : one)) : held),
  })

  return (
    <Graph
      label={props.label}
      nodes={nodes}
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
      onMove={node.events.includes('move') ? (id, place) => move({ id, ...place }) : undefined}
      onConnect={on('connect', (from: string, to: string) => ({ from, to }))}
      onDisconnect={on('disconnect', (from: string, to: string) => ({ from, to }))}
      onOpen={on('open', (id: string) => id)}
      onAdd={on('add', (place: { x: number; y: number }) => place)}
    />
  )
}
