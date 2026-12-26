import type { NetworkAdminView } from '@/types/api'

export function listed(text: string): string[] {
  return text
    .split(',')
    .map((entry) => entry.trim())
    .filter(Boolean)
}

type Answered = { props: { errors: object; network?: NetworkAdminView } }

export const storedNetwork = ({ props }: Answered) => props.network
