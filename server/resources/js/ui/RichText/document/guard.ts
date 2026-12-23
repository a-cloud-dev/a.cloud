import { Plugin, PluginKey, type Transaction } from 'prosemirror-state'
import { serializeNode } from '../model/serialize'
import type { DocNode } from '../model/wire'
import { validateDocument, type Problem } from './validate'

export function documentGuard(refused: (problem: Problem) => void, isFromOthers: (tr: Transaction) => boolean = () => false, judged: (doc: DocNode) => DocNode = (doc) => doc): Plugin {
  return new Plugin({
    key: new PluginKey('richGuard'),
    filterTransaction: (tr) => {
      if (!tr.docChanged || isFromOthers(tr)) return true
      const verdict = validateDocument(judged(serializeNode(tr.doc)))
      if (!verdict.ok) refused(verdict.problem)
      return verdict.ok
    },
  })
}
