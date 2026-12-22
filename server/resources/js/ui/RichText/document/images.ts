import { Plugin, PluginKey } from 'prosemirror-state'
import { Decoration, DecorationSet } from 'prosemirror-view'
import { dataImageAllowed } from '../paste/styleFilter'
import { MAX_UPLOAD_BYTES } from './limits'

export type RichTextImage = { src: string; url: string }

const embedded = (src: string): boolean => dataImageAllowed(src, MAX_UPLOAD_BYTES)
const shownFrom = (url: string): boolean => embedded(url) || url.startsWith('blob:') || (url.startsWith('/') && !/^\/[/\\]/.test(url))

export function embeddedOnly(src: string): string {
  return embedded(src) ? src : ''
}

export function imageSources(images: () => readonly RichTextImage[]): Plugin {
  return new Plugin({
    key: new PluginKey('richImages'),
    props: {
      decorations: (state) => {
        const urls = new Map(images().filter(({ url }) => shownFrom(url)).map(({ src, url }) => [src, url]))
        if (urls.size === 0) return null
        const found: Decoration[] = []
        state.doc.descendants((node, pos) => {
          const url = node.type.name === 'image' ? urls.get(String(node.attrs.src)) : undefined
          if (url !== undefined) found.push(Decoration.node(pos, pos + node.nodeSize, { src: url }))
          return !node.isTextblock || node.childCount > 0
        })
        return DecorationSet.create(state.doc, found)
      },
    },
  })
}
