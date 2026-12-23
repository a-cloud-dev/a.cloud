import { Plugin, PluginKey, type Transaction } from 'prosemirror-state'
import { serializeNode } from '../model/serialize'
import { validateDocument, type Problem } from './validate'

export function documentGuard(refused: (problem: Problem) => void, isFromOthers: (tr: Transaction) => boolean = () => false): Plugin {
  return new Plugin({
    key: new PluginKey('richGuard'),
    filterTransaction: (tr) => {
      if (!tr.docChanged || isFromOthers(tr)) return true
      const verdict = validateDocument(serializeNode(tr.doc))
      if (!verdict.ok) refused(verdict.problem)
      return verdict.ok
    },
  })
}
