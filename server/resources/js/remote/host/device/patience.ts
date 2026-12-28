export const inTime = <Answer>(work: Promise<Answer>, limit: number, instead: Answer): Promise<Answer> =>
  Promise.race([
    work.catch((cause: unknown) => {
      console.warn('the stores on this device', cause)
      return instead
    }),
    new Promise<Answer>((resolve) => AbortSignal.timeout(limit).addEventListener('abort', () => resolve(instead))),
  ])
