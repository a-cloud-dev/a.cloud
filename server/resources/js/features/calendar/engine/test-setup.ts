import { beforeAll } from 'vitest'
import { ensureTemporal } from '@/ui/schedule/temporal'

beforeAll(async () => {
  await ensureTemporal()
})
