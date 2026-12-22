import { beforeAll } from 'vitest'
import { ensureTemporal } from './temporal'

beforeAll(async () => {
  await ensureTemporal()
})
