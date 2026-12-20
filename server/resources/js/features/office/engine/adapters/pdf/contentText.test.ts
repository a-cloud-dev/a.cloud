import { describe, expect, it } from 'vitest'
import type { CommandDescriptor } from '@/ui/editor/engine/types'
import { canEditContentText, LIST_TEXT_LINES, parseSourceLines, replacementOf, REPLACE_TEXT_LINE, validReplacement } from './contentText'

const command = (id: string, enabled = true): CommandDescriptor => ({
  id, enabled, label: '', location: '', params: '', shortcut: '', disabledReason: null, replayable: false, localOnly: true,
})

describe('guarded PDF source text', () => {
  it('requires both available engine commands and a writable local session', () => {
    const commands = [command(LIST_TEXT_LINES), command(REPLACE_TEXT_LINE)]
    expect(canEditContentText(commands, false, false)).toBe(true)
    expect(canEditContentText(commands, true, false)).toBe(false)
    expect(canEditContentText(commands, false, true)).toBe(false)
    expect(canEditContentText([], false, false)).toBe(false)
    expect(canEditContentText(commands.slice(1), false, false)).toBe(false)
    expect(canEditContentText([commands[0], command(REPLACE_TEXT_LINE, false)], false, false)).toBe(false)
  })

  it('accepts only a well-formed current-page revision ticket', () => {
    const row = { line: 4, text: 'State: OPEN', baseline: [78, 260], rect: [78, 260, 100, 274] }
    const result = { page: 2, revision: 17, lines: [row] }
    const ticket = parseSourceLines(result, 2, 17)
    expect(ticket).not.toBeNull()
    if (ticket) expect(replacementOf(ticket, ticket.lines[0], 'State: DONE')).toEqual({
      page: 2, line: 4, expectedRevision: 17, expectedText: 'State: OPEN', baseline: [78, 260], text: 'State: DONE',
    })
    expect(parseSourceLines({ ...result, lines: [] }, 2, 17)?.lines).toEqual([])
    expect(parseSourceLines(result, 1, 17)).toBeNull()
    expect(parseSourceLines(result, 2, 18)).toBeNull()
    expect(parseSourceLines({ ...result, lines: [row, row] }, 2, 17)).toBeNull()
    expect(parseSourceLines({ ...result, lines: [{ ...row, baseline: [78, Infinity] }] }, 2, 17)).toBeNull()
  })

  it('requires a changed, equal-length printable source-text replacement', () => {
    expect(validReplacement('State: OPEN', 'State: DONE')).toBe(true)
    for (const draft of ['', 'State: OPEN', 'State: DONE!', 'State: DÖNE', 'State:\nDONE', ' State:DONE', 'State:DONE ']) {
      expect(validReplacement('State: OPEN', draft)).toBe(false)
    }
  })
})
