export type ContentsSetup = { title: string; levels: number; pageNumbers: boolean; hyperlinks: boolean }

export const CONTENTS_LEVELS = [1, 2, 3, 4, 5, 6, 7, 8, 9] as const

export function contentsOptions(setup: ContentsSetup, fallbackTitle: string): ContentsSetup | null {
  if (!Number.isInteger(setup.levels) || setup.levels < 1 || setup.levels > 9 || setup.title.length > 1024) return null
  return { ...setup, title: setup.title.trim() || fallbackTitle }
}

export function canWriteContents(readOnly: boolean, collab: boolean, selectedText: string, selectionCount: number): boolean {
  return !readOnly && !collab && selectedText.length === 0 && selectionCount === 0
}
