export const warnOfReading = (app: string, path: string): void =>
  console.warn(`plugin ${app}: GET ${path.split(/[?#]/, 1)[0]} failed. A begun form only reads before the person presses or types something: does this route store anything?`)
