import { vi } from 'vitest'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original()), Head: () => null }))
