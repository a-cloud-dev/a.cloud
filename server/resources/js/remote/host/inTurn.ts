export function inTurn<M>(hear: (message: M) => void, needs: (message: M) => Promise<unknown> | undefined) {
  let waiting: M[] = []
  let turn: object | null = null

  const say = (message: M) => {
    if (turn) return void waiting.push(message)
    const way = needs(message)
    if (!way) return hear(message)
    const mine = {}
    turn = mine
    const go = () => {
      if (turn !== mine) return
      const behind = waiting
      drop()
      hear(message)
      behind.forEach(say)
    }
    way.then(go, go)
  }

  const drop = () => {
    waiting = []
    turn = null
  }

  return { say, drop }
}
