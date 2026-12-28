import type { Tree } from '@a-cloud/ui/check'

const SHOWN = new Set(['Callout', 'Heading', 'Image', 'Markdown', 'Properties', 'Property', 'Row', 'Section', 'Stack', 'Text'])

export function onlySays({ nodes }: Tree, children: readonly (number | string)[]): boolean {
  return children.every((child) => {
    if (typeof child === 'string') return true
    const node = nodes.get(child)
    return node !== undefined && SHOWN.has(node.type) && node.events.length === 0 && onlySays({ nodes, roots: [] }, node.children)
  })
}
