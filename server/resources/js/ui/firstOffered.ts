const ADDRESS = /^(?:[^<]*<)?[^\s@<>]+@[^\s@<>]+\.[^\s@<>]{2,}>?$/

const AT_HOME = /^[^\s@<>]+@[^\s@<>]+$/

export const NOBODY = -1

export function firstOffered(typed: string, offered: readonly (readonly (string | undefined)[])[]): number {
  if (!ADDRESS.test(typed.trim())) return 0
  const wanted = typed.trim().toLowerCase()
  return offered.findIndex((words) => words.some((word) => word?.toLowerCase() === wanted))
}

export const mayBeAddress = (typed: string): boolean => AT_HOME.test(typed.trim())
