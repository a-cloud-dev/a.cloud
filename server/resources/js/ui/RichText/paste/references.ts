import type { Node as PmNode } from 'prosemirror-model'

export type References = { images: ReadonlySet<string>; links: ReadonlySet<string> }

export class KnownReferences implements References {
  readonly images = new Set<string>()
  readonly links = new Set<string>()
  private readonly seen = new WeakSet<PmNode>()

  remember(node: PmNode): void {
    if (this.seen.has(node)) return
    this.seen.add(node)
    const { src, href } = node.attrs
    if (node.type.name === 'image' && typeof src === 'string' && !src.startsWith('data:')) this.images.add(src)
    if ((node.type.name === 'fileEmbed' || node.type.name === 'issueEmbed') && typeof href === 'string') this.links.add(href)
    node.forEach((child) => this.remember(child))
  }
}
