import { Plugin, PluginKey, type Transaction } from 'prosemirror-state'
import { DOCUMENT_BYTES } from '@a-cloud/ui/protocol'
import { FROM_OUTSIDE } from '../engine/TextEngine'
import { serializeNode } from '../model/serialize'
import type { DocNode } from '../model/wire'
import type { Measure } from './size'
import { validateDocument, type Problem } from './validate'

type Guarded = { measure: Measure; refused: (problem: Problem) => void; isFromOthers?: (tr: Transaction) => boolean; judged?: (doc: DocNode) => DocNode }

export function documentGuard({ measure, refused, isFromOthers = () => false, judged = (doc) => doc }: Guarded): Plugin {
  const problemOf = (tr: Transaction): Problem | null => {
    const verdict = validateDocument(judged(serializeNode(tr.doc)))
    if (!verdict.ok) return verdict.problem
    const bytes = measure(tr.doc)
    return bytes > DOCUMENT_BYTES && bytes > measure(tr.before) ? 'tooLarge' : null
  }
  return new Plugin({
    key: new PluginKey('richGuard'),
    filterTransaction: (tr) => {
      if (!tr.docChanged || isFromOthers(tr) || tr.getMeta('appendedTransaction') || tr.getMeta(FROM_OUTSIDE)) return true
      const problem = problemOf(tr)
      if (problem) refused(problem)
      return problem === null
    },
  })
}
