export function createRunning() {
  let open = new Set<object>()
  return {
    isNone: () => open.size === 0,
    count: () => open.size,
    begin: (): (() => boolean) => {
      const one = {}
      open.add(one)
      return () => open.delete(one)
    },
    drop: () => {
      open = new Set()
    },
  }
}
