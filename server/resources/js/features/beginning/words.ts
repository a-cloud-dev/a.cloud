const HIDDEN = /\p{Cf}/gu
const CONTROL = /\p{Cc}/gu
const IN_TEXT = /[^\P{Cc}\n\t]|\p{Cf}/gu
const SPACES = /\s+/gu
const LINE_ENDS = /\r\n?/g

function cut(text: string, most: number): string {
  const signs = [...text]
  return signs.length <= most ? text : `${signs.slice(0, most - 1).join('').trimEnd()}…`
}

export const lineOf = (text: string, most: number): string => cut(text.replace(HIDDEN, '').replace(SPACES, ' ').replace(CONTROL, '').trim(), most)

export const textOf = (text: string, most: number): string => cut(text.replace(LINE_ENDS, '\n').replace(IN_TEXT, '').trim(), most)
