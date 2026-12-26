export const cspNonce: string | undefined = document.querySelector<HTMLMetaElement>('meta[name="csp-nonce"]')?.content

Object.assign(globalThis, { __webpack_nonce__: cspNonce })
