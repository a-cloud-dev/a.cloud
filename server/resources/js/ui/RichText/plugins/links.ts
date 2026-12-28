import { Plugin, PluginKey } from 'prosemirror-state'
import { isActiveHref } from '@/href'

export function navigableHref(href: string | null | undefined, wanted: boolean): string | null {
  return wanted && href && isActiveHref(href) ? href : null
}

export function linkNavigation(navigate: (href: string) => void): Plugin {
  return new Plugin({
    key: new PluginKey('richLinks'),
    props: {
      handleClick: (view, _pos, event) => {
        const target = event.target
        if (!(target instanceof HTMLElement)) return false
        const anchor = target.closest('a')
        const href = navigableHref(anchor?.getAttribute('href'), event.ctrlKey || event.metaKey || !view.editable)
        if (href === null) return false
        event.preventDefault()
        navigate(href)
        return true
      },
    },
  })
}

export function expandToggle(isRead: () => boolean): Plugin {
  return new Plugin({
    key: new PluginKey('richExpand'),
    props: {
      handleDOMEvents: {
        mousedown: (view, event) => {
          const target = event.target
          if (isRead() || !(target instanceof HTMLElement) || target.dataset.expandTitle === undefined || event.offsetX > 26) return false
          const inside = view.posAtDOM(target, 0)
          const $pos = view.state.doc.resolve(inside)
          const expand = $pos.node($pos.depth - 1)
          if (expand.type.name !== 'expand') return false
          const at = $pos.before($pos.depth - 1)
          view.dispatch(view.state.tr.setNodeMarkup(at, undefined, { ...expand.attrs, open: expand.attrs.open === false }).setMeta('addToHistory', false))
          event.preventDefault()
          return true
        },
      },
    },
  })
}
