import { execFileSync } from 'node:child_process'

export const DATABASE = process.env.E2E_DB_URL ?? 'postgres://acloud@127.0.0.1:5499/acloud_e2e'

const ROOM = /^![A-Za-z0-9_.:-]+$/

export function fillRoom(room: string, count: number, batch = 'first'): void {
  if (!/^[a-z]+$/.test(batch)) throw new Error(`not a batch name: ${batch}`)
  if (!ROOM.test(room)) throw new Error(`not a room id: ${room}`)
  const statement = `
    WITH last AS (SELECT * FROM chat_events WHERE room_id = '${room}' ORDER BY depth DESC LIMIT 1),
    stream AS (UPDATE chat_streams SET pos = pos + ${count} WHERE name = 'events' RETURNING pos - ${count} AS start),
    head AS (UPDATE chat_rooms SET head_event_id = '$long' || md5('${room}${batch}' || ${count}), head_depth = last.depth + ${count}, last_stream_pos = stream.start + ${count} FROM last, stream WHERE chat_rooms.room_id = last.room_id)
    INSERT INTO chat_events (stream_pos, event_id, room_id, depth, event_type, sender, origin_server_ts, content, canonical)
    SELECT stream.start + n, '$long' || md5('${room}${batch}' || n), last.room_id, last.depth + n, 'm.room.message',
      CASE WHEN (n / 4) % 3 = 0 THEN '@bea:elsewhere.example' ELSE last.sender END,
      last.origin_server_ts - (${count} - n) * 70000::bigint,
      jsonb_build_object('msgtype', 'm.text', 'body', 'Message ' || n || repeat(' the plan for the release is ready', n % 9)), '{}'
    FROM last, stream, generate_series(1, ${count}) AS n`
  execFileSync('psql', [DATABASE, '-v', 'ON_ERROR_STOP=1', '-q', '-c', statement])
}
