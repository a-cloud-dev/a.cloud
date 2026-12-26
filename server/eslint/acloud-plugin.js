function isUseState({ callee }) {
  const name = callee.type === 'MemberExpression' ? callee.property : callee
  return name.type === 'Identifier' && name.name === 'useState'
}

function walk(node, visitorKeys, visit) {
  if (!node || typeof node.type !== 'string') return
  visit(node)
  for (const key of visitorKeys[node.type] ?? []) {
    const child = node[key]
    if (Array.isArray(child)) child.forEach((item) => walk(item, visitorKeys, visit))
    else walk(child, visitorKeys, visit)
  }
}

function findVariable(scope, name) {
  for (let current = scope; current; current = current.upper) {
    const found = current.set.get(name)
    if (found) return found
  }
  return null
}

function readsPageData(init) {
  if (!init) return false
  let found = false
  const stack = [init]
  while (stack.length > 0) {
    const node = stack.pop()
    if (!node) continue
    if (node.type === 'CallExpression' && node.callee.type === 'Identifier' && node.callee.name === 'usePage') found = true
    if (node.type === 'MemberExpression') stack.push(node.object)
    if (node.type === 'CallExpression') stack.push(node.callee)
  }
  return found
}

const noComments = {
  meta: { type: 'problem', schema: [], messages: { comment: 'Comments are banned. Rename things so the code says it, or fix the cause.' } },
  create(context) {
    const { sourceCode } = context
    const report = () => {
      for (const comment of sourceCode.comments ?? sourceCode.getAllComments()) context.report({ loc: comment.loc, messageId: 'comment' })
    }
    return { Program: report, StyleSheet: report }
  },
}

const stateDiscipline = {
  meta: {
    type: 'problem',
    schema: [{ type: 'object', properties: { allowParamState: { type: 'boolean' } }, additionalProperties: false }],
    messages: {
      copiesProps:
        'useState must not copy props or page props. Read them directly, derive during render, use an uncontrolled input with defaultValue, or reset with `key`.',
    },
  },
  create(context) {
    const allowParamState = context.options[0]?.allowParamState === true
    return {
      CallExpression(node) {
        const argument = node.arguments[0]
        if (allowParamState || !argument || !isUseState(node)) return
        const sourceCode = context.sourceCode
        let copies = false
        walk(argument, sourceCode.visitorKeys, (inner) => {
          if (inner.type === 'CallExpression' && inner.callee.type === 'Identifier' && inner.callee.name === 'usePage') copies = true
          if (inner.type !== 'Identifier') return
          const scope = sourceCode.getScope(inner)
          const variable = findVariable(scope, inner.name)
          if (!variable) return
          for (const definition of variable.defs) {
            const insideArgument = definition.name.range[0] >= argument.range[0] && definition.name.range[1] <= argument.range[1]
            if (insideArgument) continue
            if (definition.type === 'Parameter') copies = true
            if (definition.type === 'Variable' && readsPageData(definition.node.init)) copies = true
          }
        })
        if (copies) context.report({ node, messageId: 'copiesProps' })
      },
    }
  },
}

const tabTitle = {
  meta: { type: 'problem', schema: [], messages: { head: 'Page from @/ui/Page names the browser tab after its title. Pass tab when the tab says something else.' } },
  create(context) {
    return {
      'ImportDeclaration[source.value="@inertiajs/react"] > ImportSpecifier[imported.name="Head"]': (node) => context.report({ node, messageId: 'head' }),
    }
  },
}

export default { rules: { 'no-comments': noComments, 'state-discipline': stateDiscipline, 'tab-title': tabTitle } }
