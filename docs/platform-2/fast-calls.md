# Fast calls between plugins

A call from one plugin to another should cost so little that nobody designs around it. It still crosses a sandbox: memory is separate, values are copied once, and the right to call is checked every time. This page says how that check and that copy become cheap. The goals are below; the state table says what was measured.

## Where the time went before

| Step | Before | Problem |
| --- | --- | --- |
| Check the right to call | At least two SQL queries per hop | Dominates everything else |
| Prepare the provider | A fresh store per hop | Repeated for every call of one request |
| Move values | Every byte of a list becomes a separate value of 32 bytes | Files and large results |
| Audit | A record per hop | Must not block the call |

## Goals

| Case | Goal |
| --- | --- |
| Hop with small values, provider already used in this request | 2 µs median |
| Hop with small values, first use in this request | 15 µs median |
| Moving 1 MiB of bytes | At most twice the time of two plain memory copies |
| SQL queries for the right to call, per hop | 0 |
| Time until a revocation is effective everywhere | Before the request that revoked it returns, 4 s at most |

## Rights in memory, never stale

Each node holds an immutable snapshot of everything a check needs: active generation, bindings, grants, approvals, revoked edges, trust, zones, switched-off apps and disabled accounts. A check reads one atomic pointer and does a few lookups.

A cache must not delay a revocation. Therefore:

1. Every change of a right raises a revision in the same transaction as the change.
2. The node that made the change installs the new snapshot before it answers the administrator.
3. Other nodes hold a short lease on their snapshot. A change is reported as done when every node has confirmed the new revision or its lease has run out.
4. A node that cannot renew its lease, or lost its notification channel, stops using the snapshot and asks the database. If that fails too, the call is denied.
5. Changes made past the application, directly in the database, raise the revision by trigger.

The check runs on every hop, also on the second call to the same provider. Only its cost changes.

## One provider instance per request

Within one request the same provider, digest, caller and tenant may keep its instance and be called again. It ends with the request. Instances are never shared between requests, users or tenants, so no guest state can leak. A trap ends the instance. A provider that is already on the call stack is refused as before.

## Values

- Lists of bytes and numbers are copied as one block from memory to memory, with bounds checked once.
- The path for a function is prepared at activation, from the types of both components: no name lookup and no type inspection per call.
- Limits on size, fuel, time and depth stay.

Linking components directly inside one store is the comparison to beat. It is used only if a prototype keeps the check on every call, separate limits per plugin and contained traps. Otherwise the broker stays the only path.

## Interface rules

- One interface per purpose, versioned, small. No interface that takes a name of an operation and JSON.
- Typed records and variants. Expected failures are a typed `error`, never a trap and never a text to parse.
- Batches and pages where a caller would loop: `get-many(ids)`, `list(cursor, limit)`.
- The caller never passes identity, tenant or rights. They come from the invocation.
- Changes take the version the caller has seen and return a conflict instead of overwriting.
- Large content travels as a reference to a blob, not through three plugins.
- Every function documents its limits. The SDK generates bindings, so a call reads like a normal function call.

## Working with another plugin's data

A plugin never reads or writes the tables of another plugin. Writing there would skip its checks, history and notifications, and every schema change would break its neighbours.

| Need | Way |
| --- | --- |
| Read or change something of another plugin | One call for many entries: `get-many(ids)` |
| Show, filter or sort foreign data all the time | An own small copy, kept current by events |
| React to a change elsewhere | An event, stored in the same transaction as the change and delivered until it arrives |

A change in two plugins is therefore not one transaction: the second follows shortly after the first.

A shared read-only view, joined inside the database and filtered by the rights of the reader, is not planned. It is considered only if a measurement with Projects or Calendar shows that batches and events are not enough.

## Proof

A benchmark compares a hop with a native function call, a direct component link and the broker, idle and under load, with p50 and p99. Tests revoke a right between two calls of one request, on another node, with a cut notification channel and with an expired lease. A regression of more than 20 % fails the local check.

## Which rights come from where

| Check | Answered from |
| --- | --- |
| May this caller enter this plugin | The snapshot |
| May this plugin call that interface, and which provider it reaches | The snapshot |
| Account disabled, admin, network zone, exposure policy, app switched off | The snapshot |
| Approvals, revoked edges, members and digests of a generation, trust | The snapshot |
| A platform call: may this release use this interface or reach this public host, and is the account still enabled | The snapshot. The name of the app's store is kept under the same proof |
| Rights on a resource, deny rules, group membership, declared kinds, servers entered in an app | The database, on every call |

**What changed for platform calls.** Until 0.7.1 each platform call asked the database, so a grant that was taken away, an app switched off or an account disabled counted with the very next call, on every server. Now they come from the snapshot like the entry and the calls between apps. On a server that hears the notice nothing changes for the administrator: the answer still waits until every server has confirmed. On a server that hears nothing it takes up to 4 s until the next call is refused, also in the middle of a long request. Without a proof the database is asked, and without a database the call is refused: what was last known never counts. A disabled account is now refused at every platform call, before only at those that asked for the person.

**Many calls without a proof share one load.** While the proof is out, entry, calls between apps and platform calls read the whole snapshot from the database. One load runs at a time. It answers only those who asked before it began to read, whoever comes later waits for the next one, so a right taken away before the question is never answered from an older load. It first asks for the revision only: if the last load has the same one, that load still counts, for 3 s at most, so calls one after another cost one question each. Every table and column the snapshot reads raises the revision when it changes, and the 3 s hold the promised 4 s even for a change that would not. A user or generation it does not know is looked up in a whole load, because a new account does not raise the revision. However many ask at once, two loads and one or two connections are enough. A load that takes longer than 4 s has failed. A load that failed refuses everyone who waited for it, and the next question tries again.

The name, language and time zone of a person are read once for each call of an app. Whether the account is disabled is asked every time.

A user or generation that the snapshot does not know yet is looked up in the database. A refused hop is also written to the database as before.

## One number: 4 seconds

A right that was taken away is gone on every server after 4 s at most, also on a server that hears no notice or has lost the database. This holds for everything a server keeps to decide about a right.

Everything hangs on one proof, which the lease below renews every 500 ms: "the state of rights has revision N", trusted for 3 s. The fourth second is for one question to the database.

| What is kept | When it counts | Without a proof |
| --- | --- | --- |
| Entry to an app, calls between apps, platform calls, the name of the store of an app | The proof shows the revision of the snapshot | Asks the database |
| Deny rules, network zones, refused networks, servers people entered in apps, public addresses of apps, the list of apps for the menu and of the apps that open files (who may open one is asked for every request) | The proof shows the revision they were read with, noted in the same statement or before it | Asks the database |
| A sign-in with a password or an app password | Only the slow check of the password is kept. Each use asks the database whether account, password and second factor still stand. The kept name is a digest with a secret of the process, it goes after 30 s, and one person has 64 at most | Asks the database |
| A connection of a permanent part | Asked again as soon as the revision changes | Asks the database after 3 s, closes at 4 s |
| An open connection to a server entered in an app or to a public host | Only until the revision changes. The next request then opens a new one | Closes after 3 s |
| The files of an app for 15 minutes after its update, for pages still open with the edition before | Only the files are kept. Each request checks the entry to the app like any other, and the trust in the publisher in the database | Asks the database |
| The stream of an open page and its live rooms | Session, account, entry from the network the visitor comes from, and each room: asked again every second and 0.1 s after a notice | The whole stream ends 4 s after the last answer |

- An old proof does not end anything. The server asks the database once more and repeats that every 250 ms. Only when no answer has come 3.75 s after the last good one, or the right is gone, the connection closes. The last quarter of the second is for the closing itself. A database that stands still for two seconds throws nobody out; one that answers nothing for 3.75 s ends streams, rooms and connections, and the pages come back by themselves.
- A new password, a removed app password, a blocked account, a role taken over from the sign-in provider and a refused network raise the revision like every other right.
- Two things are not covered. A request that has begun runs to its end, a large download too. The stream that tells an open page "there is something new" ends at once with a notice, without one after 5 minutes at the latest. It carries no content, and what the page then loads is checked like every request. That is the stream of the shell (`news_stream.rs`). The stream of the page of an app carries what is written in its live rooms and is therefore held like them.
- Live rooms are asked about on a schedule and do not wait for a revision, because what opens a file room changes with every share, move and group, and also by the clock: a share can expire. One row that every moved file writes to would make all moves wait for each other.
- One server asks about its streams and rooms in parts of about 1,000, two at a time. A new stream goes into the first part with fewer than 100 entries, which leaves space for its rooms, and a stream that outgrows its part takes its next room to the emptiest one. So 1,000 pages that open eight rooms each make ten parts of 900. Each part is one read-only transaction that sees one state and costs **18 statements at most, for 3 rooms as for 1,000**. Each part has its own 3.75 s, so a slow one ends nothing but its own streams. The next question starts one second after the last one started, not after it ended.
- A server that could not ask says "later" and ends the stream. The page comes back after a random 2 to 20 s, then 4 to 40 s, then 6 to 60 s, so that a slow database is not met by all pages at once. It comes back at an address that says up to when it was up to date, and loads its data again only if something changed since. A server remembers changes for 60 s; when it does not know, because that is longer ago, notices were lost or it has just started, the page loads. After five tries without an answer the page loads as well. A room whose right could not be looked up is asked for again in the same rhythm (`clock.rs`: `a_server_without_a_database_lets_a_page_go_in_time_and_not_as_refused`).
- Only a room or a stream that was really refused is told so, and the editor closes.
- A room without a free seat is tried once more after 46 to 48 s, when the seats of a lost server are free again. Then the app is told that it is full. One window more than a person may have open waits 60 to 90 s between tries and loads nothing meanwhile.
- A seat ends when the page leaves the room, on every server. When its line breaks because the page is closed, the others see it go at once, and what was typed last is still taken from it for 10 s, nothing else. A lost notice or a seat that ran out is found with the next round, 10 s later at most. The page is then asked whether it is still there and takes a new seat if it is.
- A page that reads nothing cannot hold on: the end of its session or of a room does not wait for what is still being sent.
- Seats are limited: 32 rooms in one stream, 256 for one person over all servers, 100 seats in one room of which one person has 8 at most, 8,000 rooms on one server. One person has 64 open streams on one server at most, which is 64 visible windows. A seat whose server died stops counting after 45 s.
- All the connections of one server cost **6 statements at most**: the permanent parts, three for networks and rules of apps, the app passwords of everybody connected (17 ms for 8,000 connections at load average 25), the servers apps may reach. The revision is read before the question, so a change in between leads to the next question.

Measured on 2026-12-25 on a shared Mac, load average 28 to 37, unoptimised build, PostgreSQL on the same machine. Each room has another person with an own session and stream, a third each are shared things, guarded things and files in a folder shared with a group. Medians of 20.

| Rooms asked about | Statements | Time |
| --- | --- | --- |
| 1 | 15 | 6 ms |
| 3 | 18 | 9 ms |
| 100 | 18 | 27 ms |
| 1,000, one part | 18 | 162 ms |
| 8,000 in eight even parts | 8 times 18 | 875 ms, slowest 1.05 s, the longest single part 365 ms |
| 8,000 as a full server asks, 1,000 pages with eight rooms each in ten parts, load average 40 to 47 | 10 times 18 | 1.8 s, slowest 5.0 s, the longest single part 1.5 s |

A part has to be answered 3.75 s after its last good question began, and the next question begins when the last one is answered, one second after its start at the earliest. So **a round may take about 1.8 s**, not 3.75 s, if every part is to be in time again and again. Waiting for a turn counts. Both ways of dividing the rooms take equally long side by side (2.4 and 2.5 s median at load average 39 to 49), so the difference in the table is the busy machine. There even the median reached the 1.8 s and the slowest round took 5.0 s: parts that come last would be too late, their pages would lose the connection and come back. A full server is therefore not proven on such a machine. At load average 70 to 120 a single part took up to 5.2 s. A full server therefore needs a database that is not overloaded like this. An optimised build and more rooms than 8,000 were not measured; more are refused.

A kept sign-in costs one statement with an app password (0.6 ms) and two with the password of the account (2 ms), measured at load average 28. Before, it cost none and could be 30 s old.

### Every kept thing and the test that shows it gone

"Withdrawn" is a change that is announced, "silent" a server that hears no notice, "no database" one that cannot ask. All of them within 4 s, on another server than the one that changed the right unless noted.

| Kept | Withdrawn | Silent | No database |
| --- | --- | --- | --- |
| Rights of apps and calls | `rights.rs`: `a_revoked_edge_is_refused_as_soon_as_the_revocation_returned` | `a_cut_notification_channel_keeps_no_revoked_right`, `an_expired_lease_asks_the_database` | `an_unreachable_database_ends_in_denial` |
| Platform rights, public hosts and accounts | `platform_rights.rs`: `a_right_taken_away_is_refused_as_soon_as_the_change_returned`; inside a request `between_leased.rs`: `a_right_taken_away_inside_a_request_stops_its_next_call_at_once` | `a_server_that_hears_nothing_refuses_a_right_taken_away_in_time`, `a_server_that_hears_nothing_stops_the_next_call_of_a_request_in_time` | `lease.rs`: `what_was_last_known_answers_nothing_when_its_proof_ran_out`; `without_a_database_no_right_is_answered_from_what_was_last_known`, `without_a_database_the_next_call_of_a_request_is_refused` |
| Loads shared without a proof | `shared_load.rs`: `whoever_asks_after_a_withdrawal_gets_no_load_that_began_before_it`, `everyone_who_asks_without_a_proof_needs_no_more_than_two_connections`, `a_load_is_used_again_while_the_database_says_that_nothing_changed`, `a_withdrawal_that_raises_nothing_counts_in_time_all_the_same`; `raised.rs`: `every_table_and_column_the_snapshot_reads_raises_the_revision` | the same tests, their server has no proof at all | `loads.rs`: `a_load_that_failed_refuses_everyone_who_waited_and_nobody_after` |
| Name of the store of an app | `store_names.rs`: `a_store_given_to_another_publisher_is_closed_at_once` | `a_server_that_hears_nothing_closes_a_store_in_time` | `without_a_database_no_store_is_found` |
| Deny rules | `iam/nodes.rs`: `a_rule_changed_on_one_node_counts_on_the_other_at_once` | `a_node_that_hears_nothing_knows_a_new_rule_in_time` | none, asks the database each time |
| Networks and refused networks | `component_activation/clock.rs` | `a_server_that_hears_nothing_knows_a_refused_network_in_time` | the same test |
| Public addresses of apps | `served.rs`: `a_withdrawn_app_and_a_removed_person_are_out_with_the_next_request`, same server | `served/unheard.rs` | none, asks the database each time |
| Apps that open files | `store_open.rs`: `the_default_is_the_persons_then_the_administrators_and_a_switched_off_app_is_gone`, same server | `a_server_that_hears_nothing_offers_an_app_without_the_right_to_files_no_longer_in_time` | none, asks the database each time |
| Sign-ins with a password | `it/accounts_review.rs`: `revoked_tokens_stop_working_in_other_processes` | `a_server_that_hears_nothing_ends_kept_sign_ins_in_time` | the same test |
| Ports and their connections | `parts_changes.rs`: port, app off, app removed | `component_http/clock.rs`: `a_server_that_hears_nothing_closes_a_port_in_time` | `a_server_without_a_database_closes_a_port_in_time` |
| Connections of a person to a port | `parts.rs`: app password, account, zone | `a_node_that_hears_nothing_closes_the_connections_of_a_deleted_app_password`, `clock.rs`: `a_server_that_hears_nothing_closes_a_port_outside_the_network` | as the port |
| Connections an app opens | `parts_outgoing.rs`: `a_withdrawn_right_ends_what_is_open_on_every_node_and_opens_nothing_more` | `a_node_that_hears_nothing_ends_what_is_open_in_time` | `a_node_without_a_database_ends_what_is_open_in_time` |
| Work of a permanent part | `parts_work.rs`: `a_part_with_work_runs_on_when_no_port_is_allowed_any_more`, same server | `a_node_that_hears_nothing_ends_the_work_of_a_switched_off_app_in_time` | as the port |
| Open connections to entered servers | `withdrawal.rs`: `withdrawing_closes_the_connection_that_was_kept` for right, entry and app | `a_server_that_no_longer_knows_the_rights_closes_what_it_kept` | the same test |
| An answer still arriving from an entered server | `withdrawing_ends_an_answer_that_is_still_arriving` | the same test, its server has no proof at all | `without_a_database_an_answer_that_is_still_arriving_ends` |
| Live rooms | `live.rs`, `live_guards.rs`: share, person, app, guard | `clock.rs`: `a_server_that_hears_nothing_closes_a_room_in_time` | `a_server_without_a_database_lets_a_page_go_in_time_and_not_as_refused` |
| Stream of the page of an app | `live_sessions.rs`: `a_stream_ends_with_its_session`, `a_stream_ends_when_its_address_is_no_longer_in_the_network` | `a_server_that_hears_nothing_ends_a_stream_with_its_session`, `a_server_that_hears_nothing_ends_a_stream_outside_the_network` | as the rooms |
| Idle connection to a public host | `suite/border.rs`: `an_open_connection_to_a_network_refused_since_carries_no_further_request`, same server | kept in the same place as for entered servers, no test of its own | the same |

Without such a test, because the promise does not hold there:

| Kept | How long | What it can do |
| --- | --- | --- |
| Stream "there is something new" (`news_stream.rs`) | Ends at once with a notice (`an_ended_session_closes_its_stream_at_once`), otherwise 5 minutes | Says that there is something, never what |
| A request that has begun, also a download or an answer of an app | To its end | What it was allowed when it began |
| An answer still arriving from a public host an app may call | The time limit of the request | The connection is not tied to an app. Each new request is checked |
| Database logins of an app (`crates/store/src/pool.rs`) | Idle 30 s | Reached only through a call, and each call is checked |
| An action the assistant waits to have confirmed (`ai/pending.rs`) | 10 minutes | App, zone and rights are checked again when it is confirmed |
| Keys and addresses of a sign-in provider (`crates/sso`) | 10 minutes and 1 hour | A key the provider withdrew signs in until then |
| Own network addresses (`outward/surroundings.rs`) | 60 s | A new own address counts as foreign until then |

Deny rules are read from `iam_rules` through `crates/rights`, which the capabilities call for every right on a resource. Deny rules, group membership, resource shares and declared kinds are not in the snapshot, so it cannot keep them alive after a revocation. Whoever moves one of them into it has to add its table to the revision triggers first (`iam_rules`, `group_members`, the resource tables; accounts and artifacts are covered) and a test that revokes it.

## How the rights check stays correct

The database holds one revision. Deferred triggers raise it once in every transaction that changes something a check reads, including plain SQL, and announce it on the channel `acloud_plugin_rights`.

A node renews its lease every 500 ms: in one statement it locks the revision row for reading and records itself and the revision it holds. That lock waits for every uncommitted change and makes every later change wait for the renewal. A lease counts from the moment before the renewal started, on the node's own monotonic clock and also on its wall clock, and is trusted for 3 s. A new snapshot is installed only while the node's row is still there.

Whoever changes a right in the core ends the transaction with `commit_rights`. Before the commit it asks, over the connection of the transaction, whether the revision was raised, and notes the new number for the request it runs in. A request without such a note asks nothing and waits for nobody: an upload never does.

A request with a note calls `settle_rights` before it answers. It waits until every node row shows that revision, at most 4 s after the commit, the wait for a connection included. Then the answer is the normal one in every case: the change is stored, and a node that did not confirm has lost its lease by then. The rows of such nodes are removed right after the answer, and the log says so. A place that changes rights without `commit_rights` would only be answered too early, the lease ends either way.

### A node that does not answer

A node that died, or cannot reach the database, keeps its row. The request that changed a right then takes 4 s. What holds during those 4 s:

- The request has not been answered, so nothing is reported as done. The server logs how many nodes did not confirm. The answer to the administrator does not name them.
- The silent node may still use its old snapshot while its lease lasts, at most 3 s. The revocation is committed but not yet effective there.
- After that it has no lease. It asks the database, which already has the revocation, and if it cannot, it denies.

Proof, where no file is named in `crates/core/tests/component_activation/rights.rs`:

| Statement | Test |
| --- | --- |
| The request is not answered while a node is unconfirmed, the node is counted, and without its lease it denies | `a_node_that_cannot_confirm_is_reported_and_denies_without_its_lease` |
| Without a lease a node uses the database, not old rights | `an_expired_lease_asks_the_database` |
| A change of rights is noted for its request, another change is not | `raises.rs`: `every_change_of_rights_is_noted_for_its_request`, `a_change_that_touches_no_right_is_not_noted` |
| Without a free connection the answer comes after 4 s | `raises.rs`: `without_a_free_connection_the_answer_comes_within_the_promised_time` |
| A stored change is a success although no node can be asked, and an upload does not wait | `server/tests/settling.rs` |
| A dead node delays one request by one lease and is then removed | `a_dead_node_delays_the_request_for_one_lease_only` |
| A server that is stopped signs off before it ends, so the first change after a restart waits for nobody | `a_node_that_ended_its_lease_is_not_waited_for`, `server/tests/binary.rs` |
| An unreachable database ends in denial | `an_unreachable_database_ends_in_denial` |
| A node stopped inside a transaction holds no request up | `a_node_stopped_inside_a_transaction_holds_no_request_up` |

The renewal is one statement, so a node that stops cannot keep the lock on the revision. The removal of a silent node skips a row that is locked: its lease has run out by then either way.

Why no revoked right is used after that request returned:

- A node that acknowledged holds the new snapshot or a newer one.
- A node that did not acknowledge holds a lease that started before the change committed, so before the request began to wait. The request waited 4 s, the lease is trusted for 3 s.
- A renewal that starts after the commit reads the new revision, so it cannot extend an old snapshot.
- No clock of one machine is compared with a clock of another. The second of difference covers drift between monotonic clocks.
- A lost channel or a failed or slow renewal drops the snapshot. Correctness does not depend on the notification: the heartbeat reads the revision itself.
- A check looks at the lease before and after it evaluates, so a process paused in between asks again.
- Without a lease the check reads the database. If that fails, the call is denied.

Limits of the argument:

- A machine that is suspended so that both its monotonic and its wall clock stand still cannot notice it. No lease based on time can.
- `session_replication_role = replica` and writing with triggers disabled bypass the revision. Both need a database superuser or the table owner.
- A change made by a console command or a background job reaches every node with the next heartbeat or notification, but the command does not wait for it. Only HTTP requests wait.
- A hop that was already allowed keeps running. Revocation decides what starts, it does not stop what runs.

## Instances within one request

A provider keeps its instance for the next call of the same request when the whole call path and the digest are the same. Its globals and memory survive between those calls. This is allowed only within one request: nothing is kept for another request, user or tenant. The path is stricter than the goal above, so two plugins that call one provider never meet in its memory. A trap, a refused call or any other error discards the instance. Fuel is set for every call, the memory limit holds for the life of the instance, and a platform session still ends with the hop that opened it.

## Values

Functions with one of the parameter lists `(list<u8>)`, `(string)`, `(u32)`, `(u64)` or `(string, list<u8>)` and one result of `list<u8>`, `string`, `u32` or `result<list<u8>, string>` are bound with Wasmtime's typed functions when the plugin is linked. Bytes and text are copied as blocks, and the size limit counts them as before and is checked before the copy.

Records, variants and lists of records still travel as one value per field. Copying them as blocks would need an implementation of `ComponentType` or `Lift` for a layout known only at run time. Those are `unsafe` traits, and this workspace forbids `unsafe`.

## Budgets

Calls to other plugins and calls to the platform are counted apart, each per chain: 256 hops and 10,000 platform calls. Neither can be spent for the other. A platform call costs the broker under 13 µs (10,000 calls of an empty provider finished within 0.13 s at load average 22) and a statement at least one database round trip of 61 to 73 µs, so 10,000 of them take about a second: the deadline and the fuel stay the real bound, and the count stops a runaway loop.

## Direct linking

A consumer and a provider composed into one component and run in one store cost 0.04 µs for a small repeated call, so the broker's repeated hop is about a hundred times dearer. It is not used:

- There is no place for the host to check the right to call, or to write the audit record, unless a host function sits between the two, which is the broker again.
- Fuel and memory are limited per store, so both plugins would share one limit.
- A trap poisons the whole store, so a provider could take its caller down.

## Start-up cost and pre-initialisation

A provider pays for start-up on the first call of each request: the store, the instance, and whatever the guest itself does before it can answer. The SDK measured about 33,000 of 38,000 fuel for a small request. Parked instances remove it only for the second and later call of one request. Copy-on-write memory images should not change it: they save the host copying data segments, and fuel counts only instructions the guest runs.

Proposal, not implemented. Wasmtime ships Wizer as the crate `wasmtime-wizer`, with component support in the 48 series (`Wizer::instrument_component`, then `snapshot_component`).

1. At install, after the signature of the author's component is verified, the platform instruments it: every core module exports its globals and memories through an extra accessor instance.
2. It instantiates the instrumented component in the sandbox and calls the export `wizer-initialize`, which the SDK generates.
3. It reads memories and globals and writes a new component in which they are the initial data. The init export is removed.

Signature and digest: the author signs the original. The platform stores it unchanged and stores the result as a derived artifact with its own digest, linked to the digest of the original and to the Wizer and Wasmtime versions. Approvals, grants and audit keep naming the signed original. The derived digest is only what the loader checks before it runs the bytes. A derived artifact is never accepted from outside, and after an engine update it is built again from the original.

What a plugin may not do while it initialises:

- Call any import. The platform links only functions that trap, so there is no database, network, file, clock or random number, and no identity.
- Use `table.set`, `table.grow`, `table.fill`, `table.copy`, `table.init`, `elem.drop`, `data.drop`, garbage-collected mutation or reference types. Wizer rejects such a module. It cannot snapshot `v128` globals in components.
- Keep a resource handle or a stream. Only memories and globals survive.
- Run without limits: fuel, memory and time are bounded, and a failed initialisation fails the install.

Whatever it computes is the same for every user and tenant, so it must not depend on anything about them. Random seeds taken during initialisation would be the same everywhere: hash seeds and keys have to be drawn on first use. This needs a check in the SDK and a note to authors.

Until then start-up counts against the fuel of the chain. The plugin decides how large it is, and work that is free is work without a limit.

To verify before building it: whether Rust and componentize-js guests pass the validation above, and how much of the 33,000 fuel remains.

## The regression check

`cargo xtask ci` runs `hop_regression` in release. It never compares a time with a recorded time. Each round measures a control and the broker next to each other, and the result is the median of their ratios:

| Case | Control in the same round |
| --- | --- |
| Small value, first hop | A new store with a direct component link and one call |
| Small value, repeated hop | The same |
| 100 records, repeated hop | A repeated call over a direct link |
| 1 MiB, repeated hop | Two plain copies of 1 MiB |

A ratio more than 20 % above its recorded reference fails, after three attempts. The references are constants in `crates/runtime/tests/suite/hop_regression.rs`. They are estimates: calibrate them on a machine with a load average below 6. At load 22 the check measured 0.45, 0.15, 18.2 and 0.94 against references of 0.75, 0.22, 18 and 1.1. A change that makes a case faster on purpose lowers its reference.

## State

Release build, 10 cores, load average 16 to 29 from other work, so single values are noisy. Medians of three runs. "Before" is one run at load average 20.

| Case | Goal | Before | Now | Verdict |
| --- | --- | --- | --- | --- |
| Small value, first hop in a request | 15 µs | 13 to 15 µs | 10 to 17 µs | Met in two of three runs |
| Small value, provider already used | 2 µs | 12 to 13 µs | 3.6 to 5.4 µs | **Missed** |
| 100 records, repeated | none | 64 to 67 µs | 46 to 66 µs | One value per field, as before |
| 1 MiB of bytes, repeated | 2 × two plain copies (50 to 125 µs) | 82 to 128 ms | 55 to 67 µs | Met |
| 1 MiB of bytes, first | the same | 85 to 126 ms | 263 to 319 µs | **Missed** |
| SQL queries for the right to call | 0 | at least 2 | 0 | Met for entry and hop |
| Rights check, against PostgreSQL | none | 276 to 371 µs, 2 ms at p99 | 0.6 µs | Measured in `acloud-core`, not through the broker |
| Revocation effective everywhere | before the request returns | not guaranteed | 7 to 8 ms, 4 s with a silent node | Met for HTTP requests |
| Regression of more than 20 % fails the local check | yes | no check | check runs and passes | **Open: references not calibrated** |

For comparison, a direct component link takes 0.04 µs for a small repeated call.

| Part | State |
| --- | --- |
| Rights in memory with revision and lease | Implemented |
| Provider instance per request | Implemented |
| Block copy of lists | Bytes and text only |
| Separate budgets for plugin and platform calls | Implemented. `platform_call_benchmark` is faulty: it times the setup with the calls and prints 0 |
| Pre-initialisation at install | Proposal |
