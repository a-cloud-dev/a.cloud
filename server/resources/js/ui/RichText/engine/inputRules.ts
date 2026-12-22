import { InputRule, inputRules } from 'prosemirror-inputrules'
import type { Plugin } from 'prosemirror-state'
import { asList } from '../schema/attrGuards'
import type { ListAttrs } from '../model/wire'

function listRule(pattern: RegExp, make: () => ListAttrs): InputRule {
  return new InputRule(pattern, (state, _match, start, end) => {
    const { $from } = state.selection
    if ($from.parent.type.name !== 'paragraph' || asList($from.parent.attrs.list)) return null
    const tr = state.tr.delete(start, end)
    return tr.setNodeMarkup(tr.mapping.map($from.before()), undefined, { ...$from.parent.attrs, list: make() })
  })
}

export function listInputRules(): Plugin {
  return inputRules({
    rules: [
      listRule(/^\s*([-*•])\s$/, () => ({ numId: null, level: 0, kind: 'bullet', format: 'bullet', text: '•' })),
      listRule(/^\s*(\d+)[.)]\s$/, () => ({ numId: null, level: 0, kind: 'ordered', format: 'decimal', text: '%1.' })),
    ],
  })
}
