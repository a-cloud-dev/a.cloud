import type { EditorView } from 'prosemirror-view'
import { toggleCheckAt } from '../commands/lists'
import type { TextEngine } from './TextEngine'

export function editorClick(engine: TextEngine, view: EditorView, event: MouseEvent): boolean {
  const target = event.target
  if (!(target instanceof HTMLElement)) return false
  const commented = target.closest<HTMLElement>('[data-comment]')
  if (commented?.dataset.comment) engine.setActiveComment(commented.dataset.comment)
  if (target.dataset.check === undefined || event.offsetX > 28 || !engine.mayTick()) return false
  const found = view.posAtCoords({ left: event.clientX, top: event.clientY })
  if (!found) return false
  engine.exec(toggleCheckAt(view.state.doc.resolve(found.pos).before()))
  event.preventDefault()
  return true
}
