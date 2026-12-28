const SAID = {
  invalid: 'the store cannot do that',
  'too-large': 'that is too large for the store',
  full: 'the store is full',
  emptied: 'the browser has thrown the store away',
  unavailable: 'the store cannot be reached now',
  ended: 'the store has ended for this page',
  damaged: 'a value was changed outside of the store',
}

type StoreCode = keyof typeof SAID

export class StoreRefused extends Error {
  readonly code: StoreCode

  constructor(code: StoreCode, why?: string) {
    super(why === undefined ? SAID[code] : `${SAID[code]}: ${why}`)
    this.code = code
  }
}
