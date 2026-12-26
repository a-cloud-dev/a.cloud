import { sql } from '../../../scripts/real-server'

export const CONFIRMATION_WINDOW_SECONDS = 300

export function ageConfirmations(databaseUrl: string, seconds: number): number {
  const aged = sql(
    databaseUrl,
    `UPDATE laravel.sessions
     SET payload = jsonb_set(payload::jsonb, '{identity,confirmed}', to_jsonb((payload::jsonb #>> '{identity,confirmed}')::bigint - ${seconds}))::text
     WHERE (payload::jsonb #>> '{identity,confirmed}')::bigint > extract(epoch FROM now()) - ${seconds}
     RETURNING id`,
  )
  return aged.split('\n').filter(Boolean).length
}
