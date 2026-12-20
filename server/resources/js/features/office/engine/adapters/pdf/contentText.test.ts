import { describe, expect, it } from 'vitest'
import type { CommandDescriptor } from '@/ui/editor/engine/types'
import { type SourceLine, canEditContentText, inlineLineBox, lineViewRect, LIST_TEXT_LINES, parseSourceLines, replacementOf, REPLACE_TEXT_LINE, validReplacement } from './contentText'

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

  it('targets only engine-projected rectangles within the visible page and still gives unprojected rows a list fallback', () => {
    const row: SourceLine & { rect: number[] } = { line: 4, text: 'State: OPEN', baseline: [78, 260], rect: [78, 260, 100, 274] }
    expect(lineViewRect(row, 200, 320)).toBeNull()
    expect(lineViewRect({ ...row, viewRect: [78, 46, 22, 14] }, 200, 320)).toEqual([78, 46, 22, 14])
    const invalid: NonNullable<SourceLine['viewRect']>[] = [[-1, 0, 3, 5], [0, 0, Infinity, 4], [197, 50, 4, 5], [78, 318, 4, 3], [40, 10, 4, 0]]
    for (const rect of invalid) {
      expect(lineViewRect({ ...row, viewRect: [...rect] }, 200, 320)).toBeNull()
    }
    const result = parseSourceLines({ page: 0, revision: 1, lines: [{ ...row, viewRect: ['bad'] }] }, 0, 1)
    expect(result?.lines.map((line) => [line.text, lineViewRect(line, 200, 320)])).toEqual([['State: OPEN', null]])
  })

  it('accepts changed printable text at different lengths and leaves layout validation to the engine', () => {
    expect(validReplacement('State: OPEN', 'State: DONE')).toBe(true)
    expect(validReplacement('State: OPEN', 'State: OK')).toBe(true)
    expect(validReplacement('State: OPEN', 'State: DONE!')).toBe(true)
    for (const draft of ['', 'State: OPEN', 'State: DÖNE', 'State:\nDONE', ' State:DONE', 'State:DONE ']) {
      expect(validReplacement('State: OPEN', draft)).toBe(false)
    }
  })
  it('keeps the input centered exactly inside the rendered text rectangle at different rotations and zooms', () => {
    expect(inlineLineBox([18, 30, 52, 12], 1, 0)).toEqual({ left: 18, top: 30, width: 52, height: 12, turn: 0 })
    expect(inlineLineBox([18, 30, 12, 52], 2, 90)).toEqual({ left: -4, top: 100, width: 104, height: 24, turn: 90 })
    expect(inlineLineBox([18, 30, 12, 52], 2, -90).turn).toBe(270)
  })

})
