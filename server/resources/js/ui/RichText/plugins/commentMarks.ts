import { Plugin, PluginKey } from 'prosemirror-state'
import { Decoration, DecorationSet } from 'prosemirror-view'
import { commentRanges, docComments } from './commentRanges'
import styles from '../surface.module.css'

type CommentMarks = { active: string | null }

export const commentMarksKey = new PluginKey<CommentMarks>('commentMarks')

export const commentMarks = new Plugin<CommentMarks>({
  key: commentMarksKey,
  state: {
    init: () => ({ active: null }),
    apply: (tr, value) => tr.getMeta(commentMarksKey) ?? value,
  },
  props: {
    decorations: (state) => {
      const marks = commentMarksKey.getState(state)
      const ranges = commentRanges(state.doc)
      const resolved = new Set<string>(docComments(state.doc).filter((item) => item.resolved).map((item) => item.id))
      if (!marks || ranges.size === 0) return null
      const decorations: Decoration[] = []
      for (const [id, range] of ranges) {
        if (range.to <= range.from || resolved.has(id)) continue
        decorations.push(Decoration.inline(range.from, range.to, { class: id === marks.active ? styles.commentActive : styles.commentRange, 'data-comment': id }))
      }
      return DecorationSet.create(state.doc, decorations)
    },
  },
})
