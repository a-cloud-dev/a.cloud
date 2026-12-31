import { sql } from '../../../scripts/real-server'

export const endedManagement = (databaseUrl: string, app: { id: string; name: string }, manager: string): string =>
  sql(
    databaseUrl,
    `INSERT INTO plugin_data_owners (plugin_id, authority, name, removed_at)
     VALUES ('${app.id}', 'a maker', '${app.name}', extract(epoch FROM now())::bigint);
     INSERT INTO plugin_management_ended (plugin_id, manager_id, ended_at)
     VALUES ('${app.id}', '${manager}', extract(epoch FROM now())::bigint)`,
  )

export const stopOfARemovedApp = (databaseUrl: string, app: { id: string; name: string }, why: string): string =>
  sql(
    databaseUrl,
    `INSERT INTO plugin_data_owners (plugin_id, authority, name, removed_at)
     VALUES ('${app.id}', 'a maker', '${app.name}', extract(epoch FROM now())::bigint);
     INSERT INTO plugin_stops (plugin_id, stopped_at, stopped_by, what, why)
     SELECT '${app.id}', extract(epoch FROM now())::bigint, min(id), 'app', '${why}' FROM users`,
  )

export const unfinishedRun = (databaseUrl: string, manager: string, set: string): string =>
  sql(
    databaseUrl,
    `INSERT INTO plugin_set_runs (manager_id, set_name, server, brought, begun_at)
     VALUES ('${manager}', '${set}', 'a server', '{"sources": [], "trusted": []}', extract(epoch FROM now())::bigint)`,
  )

export const managedByAProgram = (databaseUrl: string, app: string, manager: string): string =>
  sql(
    databaseUrl,
    `INSERT INTO app_managers (id, made_at) VALUES ('${manager}', extract(epoch FROM now())::bigint) ON CONFLICT DO NOTHING;
     INSERT INTO plugin_management (plugin_id, manager_id, set_name, since)
     VALUES ('${app}', '${manager}', 'main', extract(epoch FROM now())::bigint)`,
  )
