export const closes =
  (mine: unknown) =>
  <T>(shown: T): T | null =>
    shown === mine ? null : shown
