import { describe, expect, it } from 'vitest'
import type { CommandDescriptor } from '@/ui/editor/engine/types'
import { asScanPlan, asScanRaster, asSearchableCopy, canMakeSearchableCopy, makeWord, SCAN_PLAN, SCAN_RASTER, SEARCHABLE_COPY, searchableName } from './ocr'

const command = (id: string, enabled = true): CommandDescriptor => ({
  id, enabled, label: '', location: '', params: '', shortcut: '', disabledReason: null, replayable: false, localOnly: true,
})

describe('searchable PDF copy contracts', () => {
  it('only offers the action with both engine commands in an authorized local edit session', () => {
    const commands = [command(SCAN_PLAN), command(SCAN_RASTER), command(SEARCHABLE_COPY)]
    expect(canMakeSearchableCopy(commands, false, false)).toBe(true)
    expect(canMakeSearchableCopy(commands, true, false)).toBe(false)
    expect(canMakeSearchableCopy(commands, false, true)).toBe(false)
    expect(canMakeSearchableCopy([command(SCAN_PLAN), command(SCAN_RASTER), command(SEARCHABLE_COPY, false)], false, false)).toBe(false)
  })

  it('validates the raster and PDF-copy response and keeps the original filename distinct', () => {
    const scan = { page: 0, png: 'iVBORw0KGgo1', width: 900, height: 800, revision: 1 }
    expect(asScanRaster(scan)).toEqual(scan)
    expect(asScanRaster({ ...scan, width: 100_000 })).toBe(null)
    expect(asScanRaster({ ...scan, revision: -1 })).toBe(null)
    expect(asSearchableCopy({ bytes: 'JVBERi0xLjU=', words: 4, pages: 2 })).not.toBe(null)
    expect(asSearchableCopy({ bytes: 'xxx', words: 4, pages: 2 })).toBe(null)
    expect(searchableName('Bescheid.PDF')).toBe('Bescheid-searchable.pdf')
  })

  it('accepts distinct bounded plan pages and rejects stale or malformed page tickets', () => {
    expect(asScanPlan({ pages: [0, 3], revision: 5 })).toEqual({ pages: [0, 3], revision: 5 })
    expect(asScanPlan({ pages: [0, 0], revision: 5 })).toBe(null)
    expect(asScanPlan({ pages: [24], revision: 5 })).toBe(null)
    expect(asScanPlan({ pages: [0], revision: -1 })).toBe(null)
  })

  it('filters malformed recognizer boxes and preserves normalized German characters', () => {
    expect(makeWord(' Grüße ', [3, 10, 52, 23], 55, 60)).toEqual({ text: 'Grüße', bbox: [3, 10, 52, 23] })
    expect(makeWord('too wide', [3, 10, 52, 23], 55, 60)).toBe(null)
    expect(makeWord('scan', [3, 10, 70, 23], 55, 60)).toBe(null)
  })
})
