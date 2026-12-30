import { sql } from '../../../scripts/real-server'

export const stopOfARemovedApp = (databaseUrl: string, app: string, why: string): string =>
  sql(
    databaseUrl,
    `INSERT INTO plugin_stops (plugin_id, stopped_at, stopped_by, what, why)
     SELECT '${app}', extract(epoch FROM now())::bigint, min(id), 'app', '${why}' FROM users`,
  )
