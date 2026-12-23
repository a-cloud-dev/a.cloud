import { color, fontName, number } from '../document/checks'

export const drawnNumber = (value: unknown): number | null => (typeof value === 'number' && number(value) ? value : null)
export const drawnColor = (value: unknown): string | null => (typeof value === 'string' && color(value) ? value : null)
export const drawnFont = (value: unknown): string | null => (typeof value === 'string' && value !== '' && fontName(value) ? value : null)

export const css = (property: string, value: number | string | null, unit = ''): string[] => (value === null ? [] : [`${property}:${value}${unit}`])
