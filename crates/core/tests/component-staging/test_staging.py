import concurrent.futures
import json
import os
import sys
from collections import namedtuple
from pathlib import Path
from threading import Barrier
from uuid import uuid4

import psycopg
from psycopg import sql

Receipt = namedtuple("Receipt", "plugin_id digest version authority interface direction")
Binding = namedtuple("Binding", "consumer consumer_digest provider provider_digest")
INTERFACE = "acloud:projects/issues@1.0.0"


def connect(url, schema):
    return psycopg.connect(url, options=f"-c search_path={schema}")


def stage(db, receipt):
    with db.transaction():
        db.execute(
            "INSERT INTO plugins(id, runtime) VALUES (%s, 'component') ON CONFLICT DO NOTHING",
            (receipt.plugin_id,),
        )
        db.execute("INSERT INTO component_artifacts VALUES (%s,%s,%s,%s,%s,%s)", receipt)


def lock_identities(db, *identities):
    rows = db.execute(
        "SELECT id, enabled, revision FROM plugins WHERE id = ANY(%s) ORDER BY id FOR UPDATE",
        (list(identities),),
    )
    return {ident: (enabled, revision) for ident, enabled, revision in rows}


def set_enabled(db, ident, enabled):
    db.execute(
        "UPDATE plugins SET enabled=%s, revision=revision+1 WHERE id=%s AND enabled<>%s",
        (enabled, ident, enabled),
    )
    db.commit()


def set_approval(db, binding, approved):
    with db.transaction():
        lock_identities(db, binding.consumer, binding.provider)
        if approved:
            db.execute("INSERT INTO component_approvals VALUES (%s,%s,%s,%s)", binding)
        else:
            db.execute("DELETE FROM component_approvals WHERE (consumer,consumer_digest,provider,provider_digest)=(%s,%s,%s,%s)", binding)
            db.execute(
                """UPDATE plugins SET revision=revision+1 WHERE id=%s
                   AND EXISTS (SELECT 1 FROM component_active a WHERE
                       (a.consumer,a.consumer_digest,a.provider,a.provider_digest)=(%s,%s,%s,%s))""",
                (binding.consumer, *binding),
            )
            db.execute(
                "DELETE FROM component_active WHERE (consumer,consumer_digest,provider,provider_digest)=(%s,%s,%s,%s)",
                binding,
            )


def activate(db, binding, expected_revision, trust):
    with db.transaction():
        rows = lock_identities(db, binding.consumer, binding.provider)
        if rows.get(binding.consumer) != (True, expected_revision):
            return False
        provider = rows.get(binding.provider)
        if provider is None or not provider[0]:
            return False
        match = db.execute(
            """SELECT c.authority, p.authority FROM component_approvals a
               JOIN component_artifacts c ON (c.plugin_id,c.digest)=(a.consumer,a.consumer_digest)
               JOIN component_artifacts p ON (p.plugin_id,p.digest)=(a.provider,a.provider_digest)
               WHERE (a.consumer,a.consumer_digest,a.provider,a.provider_digest)=(%s,%s,%s,%s)
               AND c.direction='import' AND p.direction='export' AND p.interface=c.interface""",
            binding,
        ).fetchone()
        if match is None or not set(match).issubset(trust):
            return False
        changed = db.execute(
            "UPDATE plugins SET revision=revision+1 WHERE id=%s AND revision=%s RETURNING revision",
            (binding.consumer, expected_revision),
        ).fetchone()
        if changed is None:
            return False
        db.execute(
            """INSERT INTO component_active (consumer,consumer_digest,provider,provider_digest,provider_revision,consumer_revision)
               VALUES (%s,%s,%s,%s,%s,%s)
               ON CONFLICT (consumer) DO UPDATE SET
                 previous_consumer_digest=component_active.consumer_digest,
                 previous_provider=component_active.provider,
                 previous_provider_digest=component_active.provider_digest,
                 consumer_digest=excluded.consumer_digest, provider=excluded.provider,
                 provider_digest=excluded.provider_digest, provider_revision=excluded.provider_revision, consumer_revision=excluded.consumer_revision""",
            (*binding, provider[1], changed[0]),
        )
        return True


def selected(db, consumer, trust):
    row = db.execute(
        """SELECT a.consumer_digest, a.provider_digest, c.authority, p.authority
           FROM component_active a JOIN plugins ci ON ci.id=a.consumer
           JOIN plugins pi ON pi.id=a.provider
           JOIN component_artifacts c ON (c.plugin_id,c.digest)=(a.consumer,a.consumer_digest)
           JOIN component_artifacts p ON (p.plugin_id,p.digest)=(a.provider,a.provider_digest)
           JOIN component_approvals ap ON (ap.consumer,ap.consumer_digest,ap.provider,ap.provider_digest)
             =(a.consumer,a.consumer_digest,a.provider,a.provider_digest)
           WHERE a.consumer=%s AND ci.enabled AND pi.enabled AND pi.revision=a.provider_revision AND ci.revision=a.consumer_revision""",
        (consumer,),
    ).fetchone()
    db.commit()
    return row[:2] if row and set(row[2:]).issubset(trust) else None


def revision(db, consumer):
    row = db.execute("SELECT revision FROM plugins WHERE id=%s", (consumer,)).fetchone()
    db.commit()
    return row[0]


def prior_binding(db, consumer):
    row = db.execute(
        """SELECT consumer,previous_consumer_digest,previous_provider,previous_provider_digest
           FROM component_active WHERE consumer=%s AND previous_consumer_digest IS NOT NULL""",
        (consumer,),
    ).fetchone()
    db.commit()
    return Binding(*row) if row is not None else None


def run(url, schema):
    c = Receipt("independent-consumer", "a" * 64, "1.0.0", "consumer-authority", INTERFACE, "import")
    p = Receipt("independent-provider", "b" * 64, "1.0.0", "provider-authority", INTERFACE, "export")
    p2 = p._replace(digest="c" * 64, version="1.1.0", authority="replacement-authority")
    bad = p._replace(digest="d" * 64, version="2.0.0", interface="acloud:projects/issues@2.0.0")
    trust = {c.authority, p.authority, p2.authority}
    original = Binding(c.plugin_id, c.digest, p.plugin_id, p.digest)
    replacement = original._replace(provider_digest=p2.digest)
    incompatible = original._replace(provider_digest=bad.digest)

    with connect(url, schema) as db:
        stage(db, c)
        set_enabled(db, c.plugin_id, True)
        assert not activate(db, original, revision(db, c.plugin_id), trust)

    with connect(url, schema) as db:
        assert db.execute("SELECT plugin_id FROM component_artifacts").fetchall() == [(c.plugin_id,)]
        db.commit()
        stage(db, p)
        set_enabled(db, p.plugin_id, True)
        assert not activate(db, original, revision(db, c.plugin_id), trust)
        set_approval(db, original, True)
        observed = revision(db, c.plugin_id)

    barrier = Barrier(2, timeout=5)

    def contender(_):
        with connect(url, schema) as conn:
            barrier.wait()
            return activate(conn, original, observed, trust)

    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        assert sorted(pool.map(contender, range(2))) == [False, True]

    with connect(url, schema) as db:
        assert selected(db, c.plugin_id, trust) == (c.digest, p.digest)
        stage(db, bad)
        set_approval(db, incompatible, True)
        assert not activate(db, incompatible, revision(db, c.plugin_id), trust)
        assert selected(db, c.plugin_id, trust) == (c.digest, p.digest)

        stage(db, p2)
        assert not activate(db, replacement, revision(db, c.plugin_id), trust)
        set_approval(db, replacement, True)
        assert activate(db, replacement, revision(db, c.plugin_id), trust)
        assert selected(db, c.plugin_id, trust) == (c.digest, p2.digest)
        prior = prior_binding(db, c.plugin_id)
        assert prior == original
        assert not activate(db, prior, revision(db, c.plugin_id), trust - {p.authority})
        assert selected(db, c.plugin_id, trust) == (c.digest, p2.digest)
        assert activate(db, prior, revision(db, c.plugin_id), trust)
        assert selected(db, c.plugin_id, trust) == (c.digest, p.digest)

        set_enabled(db, p.plugin_id, False)
        assert selected(db, c.plugin_id, trust) is None
        set_enabled(db, p.plugin_id, True)
        assert selected(db, c.plugin_id, trust) is None
        assert activate(db, original, revision(db, c.plugin_id), trust)
        set_enabled(db, c.plugin_id, False)
        assert selected(db, c.plugin_id, trust) is None
        set_enabled(db, c.plugin_id, True)
        assert selected(db, c.plugin_id, trust) is None
        assert activate(db, original, revision(db, c.plugin_id), trust)
        set_approval(db, original, False)
        assert selected(db, c.plugin_id, trust) is None
        assert not activate(db, original, revision(db, c.plugin_id), trust)


def run_signed_artifacts(url, schema, receipts_path):
    payload = json.loads(Path(receipts_path).read_text())
    interface = "acloud:projects/lookup@0.1.0"
    consumer = Receipt(interface=interface, **payload["consumer"])
    provider = Receipt(interface=interface, **payload["provider"])
    bad = Receipt(interface=interface, **payload["mismatched-provider"])
    assert bad.plugin_id == provider.plugin_id and bad.digest != provider.digest
    assert consumer.authority != provider.authority
    trust = {consumer.authority, provider.authority}
    binding = Binding(consumer.plugin_id, consumer.digest, provider.plugin_id, provider.digest)

    with connect(url, schema) as db:
        stage(db, consumer)
        set_enabled(db, consumer.plugin_id, True)
        assert not activate(db, binding, revision(db, consumer.plugin_id), trust)

    with connect(url, schema) as db:
        assert db.execute("SELECT plugin_id FROM component_artifacts").fetchall() == [(consumer.plugin_id,)]
        db.commit()
        stage(db, provider)
        set_enabled(db, provider.plugin_id, True)
        assert not activate(db, binding, revision(db, consumer.plugin_id), {consumer.authority})
        set_approval(db, binding, True)
        assert not activate(db, binding, revision(db, consumer.plugin_id), {consumer.authority})
        assert activate(db, binding, revision(db, consumer.plugin_id), trust)

    with connect(url, schema) as db:
        assert selected(db, consumer.plugin_id, trust) == (consumer.digest, provider.digest)
        assert db.execute(
            "SELECT count(*) FROM component_artifacts WHERE digest=%s", (bad.digest,)
        ).fetchone() == (0,)
        assert selected(db, consumer.plugin_id, {consumer.authority}) is None



def main():
    url = os.environ["STAGING_TEST_DATABASE_URL"]
    schema = f"component_staging_{uuid4().hex}"
    with psycopg.connect(url, autocommit=True) as db:
        db.execute(sql.SQL("CREATE SCHEMA {}").format(sql.Identifier(schema)))
        try:
            with connect(url, schema) as fixture:
                fixture.execute(Path(__file__).with_name("schema.sql").read_text())
            if len(sys.argv) == 2:
                run_signed_artifacts(url, schema, sys.argv[1])
                print(f"PostgreSQL {db.info.server_version}: independently signed, type-checked artifacts persisted and activated")
            else:
                run(url, schema)
                print(f"PostgreSQL {db.info.server_version}: independent staging, CAS, upgrade, revoke, disable, rollback OK")
        finally:
            db.execute(sql.SQL("DROP SCHEMA {} CASCADE").format(sql.Identifier(schema)))


if __name__ == "__main__":
    main()
