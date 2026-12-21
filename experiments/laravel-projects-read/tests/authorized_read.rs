use acloud_core::{
    Cloud, CloudConfig,
    access::{ExposurePolicy, OutsideUi, TargetKind},
    instance::InstanceChange,
    plugins::NewInstalledPlugin,
    projects::{NewIssue, NewProject, Role},
    users::NewUser,
};
use acloud_laravel_projects_read_canary::{ProjectsRead, ReadError};
use anyhow::{Context, Result};
use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel::{Application, auth::Authenticatable, hash::PasswordHash};
use serde_json::json;

const PLUGIN: &str = "projects-read-canary";

#[derive(Clone)]
struct FixtureAccount(i64);

impl Authenticatable for FixtureAccount {
    type Id = i64;
    fn auth_id(&self) -> Self::Id {
        self.0
    }
    fn auth_password(&self) -> Option<&PasswordHash> {
        None
    }
    fn remember_token(&self) -> Option<&str> {
        None
    }
}

struct FixtureUsers(acloud_core::users::Users);
impl laravel::auth::UserProvider for FixtureUsers {
    type User = FixtureAccount;
    async fn find(&self, id: &i64) -> laravel::Result<Option<FixtureAccount>> {
        match self.0.credentials(*id).await {
            Ok(credentials) => Ok(Some(FixtureAccount(credentials.user.id))),
            Err(acloud_core::Error::NotFound) => Ok(None),
            Err(error) => Err(laravel::Error::new(500, error)),
        }
    }
    async fn find_for_login(&self, _: &str) -> laravel::Result<Option<FixtureAccount>> {
        Ok(None)
    }
    async fn update_password(&self, _: &FixtureAccount, _: &PasswordHash) -> laravel::Result<()> {
        Err(laravel::abort(403))
    }
    async fn update_remember_token(&self, _: &FixtureAccount, _: &str) -> laravel::Result<()> {
        Err(laravel::abort(403))
    }
}

#[derive(Clone)]
struct IngressZone(&'static str);

#[derive(Clone)]
enum Backend {
    Native(ProjectsRead),
    #[cfg(feature = "wasm-canary")]
    Wasm(std::sync::Arc<RuntimeLifecycle>),
}

#[cfg(feature = "wasm-canary")]
struct RuntimeLifecycle {
    reader: ProjectsRead,
    guest: Vec<u8>,
    instance: tokio::sync::OnceCell<acloud_laravel_projects_read_canary::wasm::WasmProjects>,
}

#[cfg(feature = "wasm-canary")]
impl RuntimeLifecycle {
    async fn boot(&self) -> Result<()> {
        self.instance
            .get_or_try_init(|| async {
                acloud_laravel_projects_read_canary::wasm::WasmProjects::start(
                    self.reader.clone(),
                    self.guest.clone(),
                )
                .await
            })
            .await?;
        Ok(())
    }

    async fn shutdown(&self) -> Result<()> {
        if let Some(runtime) = self.instance.get().cloned() {
            runtime.stop().await?;
        }
        Ok(())
    }
}

#[cfg(feature = "wasm-canary")]
type LatestSample = std::sync::Arc<std::sync::Mutex<Option<([u128; 7], u128)>>>;

#[cfg(feature = "wasm-canary")]
#[derive(Clone, Default)]
struct ProfileSink {
    latest: Option<LatestSample>,
}

async fn probe(
    Authenticated(account): Authenticated<FixtureAccount>,
    Params(key): Params<String>,
    service: Inject<Backend>,
    zone: Inject<IngressZone>,
    #[cfg(feature = "wasm-canary")] profile: Inject<ProfileSink>,
) -> laravel::Result<Response> {
    let found = match &*service {
        Backend::Native(service) => {
            service
                .read_issue_from_host(account.auth_id(), PLUGIN, Some(zone.0), None, &key)
                .await
        }
        #[cfg(feature = "wasm-canary")]
        Backend::Wasm(runtime) => {
            let runtime = runtime.instance.get().ok_or_else(|| laravel::abort(500))?;
            use acloud_laravel_projects_read_canary::wasm::{CallBudget, CallProgress};
            let profile_call = profile
                .latest
                .as_ref()
                .map(|_| std::sync::Arc::new(CallProgress::profiled()));
            let outcome = if let Some(progress) = &profile_call {
                runtime
                    .read_bounded(
                        account.auth_id(),
                        zone.0,
                        &key,
                        CallBudget {
                            progress: progress.clone(),
                            ..CallBudget::default()
                        },
                    )
                    .await
            } else {
                runtime.read(account.auth_id(), zone.0, &key).await
            };
            let output_started = profile_call.as_ref().map(|_| std::time::Instant::now());
            let (status, body) = outcome.map_err(|error| laravel::Error::new(500, error))?;
            let status = laravel::http::StatusCode::from_u16(status)
                .map_err(|error| laravel::Error::new(500, error))?;
            if !status.is_success() {
                return Ok(status.into_response());
            }
            let json: serde_json::Value =
                serde_json::from_slice(&body).map_err(|error| laravel::Error::new(500, error))?;
            let response = Json(json).into_response();
            if let (Some(sink), Some(progress), Some(started)) =
                (&profile.latest, profile_call, output_started)
            {
                let elapsed = started.elapsed().as_nanos();
                let timings = progress
                    .timings()
                    .filter(|_| progress.read_completed() && progress.released())
                    .ok_or_else(|| laravel::abort(500))?;
                let mut sample = sink.lock().map_err(|_| laravel::abort(500))?;
                *sample = Some((timings, elapsed));
            }
            return Ok(response);
        }
    };
    match found {
        Ok(issue) => Ok(Json(
            json!({"key": issue.key, "summary": issue.summary, "resolved": issue.resolved}),
        )
        .into_response()),
        Err(ReadError::Denied) => Err(laravel::abort(403)),
        Err(ReadError::NotFound) => Err(laravel::abort(404)),
        Err(ReadError::Internal(error)) => Err(laravel::Error::new(500, error)),
    }
}

fn app(reader: Backend, users: acloud_core::users::Users, zone: &'static str) -> Application {
    build_app(
        reader,
        users,
        zone,
        #[cfg(feature = "wasm-canary")]
        ProfileSink::default(),
    )
}

fn build_app(
    reader: Backend,
    users: acloud_core::users::Users,
    zone: &'static str,
    #[cfg(feature = "wasm-canary")] profile: ProfileSink,
) -> Application {
    #[cfg(feature = "wasm-canary")]
    let startup = reader.clone();
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_URL", "http://localhost"),
            ("SESSION_DRIVER", "memory"),
            ("CACHE_STORE", "memory"),
        ])
        .with_config(|config, _| {
            use laravel::crypt::{Cipher, Encrypter};
            config.app.key = Some(Encrypter::generate_key(Cipher::Aes256Cbc));
        })
        .with_services(move |services| {
            services.instance(reader);
            services.instance(IngressZone(zone));
            services.instance(FixtureUsers(users));
            #[cfg(feature = "wasm-canary")]
            services.instance(profile);
        })
        .with_auth(|auth, _| {
            auth.session::<FixtureUsers>();
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/_canary/issues/{key}", probe);
            });
        });
    #[cfg(feature = "wasm-canary")]
    let app = app.booted(move |_| async move {
        if let Backend::Wasm(runtime) = startup {
            runtime
                .boot()
                .await
                .map_err(|error| laravel::Error::new(500, error))?;
        }
        Ok::<(), laravel::Error>(())
    });
    app.create()
}

async fn user(cloud: &Cloud, username: &str, is_admin: bool) -> Result<FixtureAccount> {
    let user = cloud
        .users
        .create(NewUser {
            username: username.into(),
            display_name: username.into(),
            email: None,
            password: "example fixture password".into(),
            is_admin,
            quota_bytes: None,
        })
        .await?;
    Ok(FixtureAccount(user.id))
}

async fn make_issue(cloud: &Cloud, owner: i64) -> Result<(i64, String)> {
    let projects = &cloud.projects;
    let project = projects
        .create(
            owner,
            &NewProject {
                key: "REF".into(),
                name: "Reference project".into(),
                kind: "kanban".into(),
                color: None,
                lead_id: None,
                description: None,
            },
        )
        .await?;
    let type_id = projects
        .config(owner, project.id)
        .await?
        .types
        .first()
        .context("missing task type")?
        .id;
    let issue = projects
        .create_issue(
            owner,
            project.id,
            &NewIssue {
                type_id,
                summary: "Visible generated issue".into(),
                description: None,
                priority: None,
                assignee_id: None,
                parent_id: None,
                sprint_id: None,
                status_id: None,
                labels: vec![],
                due_date: None,
                points: None,
                component_ids: vec![],
                version_ids: vec![],
            },
        )
        .await?;
    Ok((project.id, issue.issue.key))
}

async fn seed(cloud: &Cloud, owner: i64) -> Result<()> {
    cloud
        .plugins
        .upsert_plugin(&NewInstalledPlugin {
            id: PLUGIN.into(),
            version: "0.1.0".into(),
            source_registry_id: None,
            runtime: "builtin".into(),
            manifest_json: json!({}),
            package_blob_hash: String::new(),
            package_sha256: String::new(),
            enabled: true,
            installed_by: Some(owner),
        })
        .await?;
    cloud
        .plugins
        .replace_grants(PLUGIN, &["projects:issues:read".into()], Some(owner))
        .await?;
    set_projects_zone(cloud, "vpn").await?;
    Ok(())
}

async fn set_projects_zone(cloud: &Cloud, min_zone: &str) -> Result<()> {
    cloud
        .access
        .save_policies(&[ExposurePolicy {
            target_kind: TargetKind::App,
            target_id: "projects".into(),
            min_zone_id: min_zone.into(),
            outside_ui: OutsideUi::Hide,
            mask_metadata: true,
            allow_cross_zone_write_only: false,
        }])
        .await?;
    Ok(())
}

#[tokio::test]
async fn authenticated_projects_read_rechecks_scope_membership_zone_and_app() -> Result<()> {
    let base = anyhow::Context::context(
        std::env::var("DATABASE_URL"),
        "provide a dedicated test PostgreSQL DATABASE_URL",
    )?;
    let data = tempfile::tempdir()?;
    let cloud = Cloud::open(&CloudConfig {
        database_url: acloud_core::testing::empty_database(&base).await?,
        data: data.path().to_path_buf(),
        max_connections: 4,
    })
    .await?;
    let owner = user(&cloud, "owner", true).await?;
    let viewer = user(&cloud, "viewer", false).await?;
    let outsider = user(&cloud, "outsider", false).await?;
    let (project_id, key) = make_issue(&cloud, owner.0).await?;
    cloud
        .projects
        .set_member(owner.0, project_id, Some(viewer.0), None, Role::Viewer)
        .await?;
    seed(&cloud, owner.0).await?;

    let read = ProjectsRead {
        projects: cloud.projects.clone(),
        instance: cloud.instance.clone(),
        access: cloud.access.clone(),
        approvals: cloud.plugins.clone(),
    };
    check_requests(
        &cloud,
        Backend::Native(read.clone()),
        &owner,
        &viewer,
        &outsider,
        project_id,
        &key,
    )
    .await?;

    #[cfg(feature = "wasm-canary")]
    {
        let path = std::env::var_os("PROJECTS_CANARY_COMPONENT")
            .context("build the guest with smoke-wasm.sh first")?;
        let guest = std::fs::read(path)?;
        let runtime = std::sync::Arc::new(RuntimeLifecycle {
            reader: read,
            guest,
            instance: tokio::sync::OnceCell::new(),
        });
        let result = async {
            if std::env::var_os("PROJECTS_CANARY_BENCH").as_deref() == Some("1".as_ref()) {
                matched_benchmark(&cloud, &runtime, &viewer, &key).await;
            }
            if std::env::var_os("PROJECTS_CANARY_PHASES").as_deref() == Some("1".as_ref()) {
                phase_benchmark(&cloud, &runtime, &viewer, &key).await?;
            }
            check_requests(
                &cloud,
                Backend::Wasm(runtime.clone()),
                &owner,
                &viewer,
                &outsider,
                project_id,
                &key,
            )
            .await
        }
        .await;
        let result = if result.is_ok() {
            check_store_budgets(&runtime, viewer.0, &key).await
        } else {
            result
        };
        let shutdown = runtime.shutdown().await;
        result.and(shutdown)?;
    }
    Ok(())
}

async fn check_requests(
    cloud: &Cloud,
    read: Backend,
    owner: &FixtureAccount,
    viewer: &FixtureAccount,
    outsider: &FixtureAccount,
    project_id: i64,
    key: &str,
) -> Result<()> {
    let trusted = app(read.clone(), cloud.users.clone(), "vpn");
    let public = app(read, cloud.users.clone(), "public");
    let path = format!("/_canary/issues/{key}");
    trusted
        .get(&path)
        .acting_as(viewer)
        .await
        .assert_ok()
        .assert_json(json!({"key": key, "summary": "Visible generated issue", "resolved": false}));
    trusted
        .get(&path)
        .acting_as(outsider)
        .await
        .assert_status(404);
    public.get(&path).acting_as(viewer).await.assert_status(403);

    set_projects_zone(cloud, "admin").await?;
    trusted
        .get(&path)
        .acting_as(viewer)
        .await
        .assert_status(403);
    set_projects_zone(cloud, "vpn").await?;
    cloud.plugins.set_enabled(PLUGIN, false).await?;
    trusted
        .get(&path)
        .acting_as(viewer)
        .await
        .assert_status(403);
    cloud.plugins.set_enabled(PLUGIN, true).await?;

    cloud
        .plugins
        .replace_grants(PLUGIN, &[], Some(owner.0))
        .await?;
    trusted
        .get(&path)
        .acting_as(viewer)
        .await
        .assert_status(403);
    cloud
        .plugins
        .replace_grants(PLUGIN, &["projects:issues:read".into()], Some(owner.0))
        .await?;

    let membership = cloud
        .projects
        .members(owner.0, project_id)
        .await?
        .into_iter()
        .find(|member| member.user_id == Some(viewer.0))
        .context("missing viewer membership")?;
    cloud
        .projects
        .remove_member(owner.0, project_id, membership.id)
        .await?;
    trusted
        .get(&path)
        .acting_as(viewer)
        .await
        .assert_status(404);
    cloud
        .projects
        .set_member(owner.0, project_id, Some(viewer.0), None, Role::Viewer)
        .await?;
    trusted.get(&path).acting_as(viewer).await.assert_ok();

    let previous = cloud.instance.read().await?;
    cloud
        .instance
        .update(
            owner.0,
            &InstanceChange {
                name: previous.name,
                language: previous.language,
                start_page: previous.start_page,
                disabled_apps: vec!["projects".into()],
                links_enabled: previous.links_enabled,
                link_expiry_days: previous.link_expiry_days,
                link_password_required: previous.link_password_required,
            },
        )
        .await?;
    trusted.get(path).acting_as(viewer).await.assert_status(403);
    let restored = cloud.instance.read().await?;
    cloud
        .instance
        .update(
            owner.0,
            &InstanceChange {
                name: restored.name,
                language: restored.language,
                start_page: restored.start_page,
                disabled_apps: vec![],
                links_enabled: restored.links_enabled,
                link_expiry_days: restored.link_expiry_days,
                link_password_required: restored.link_password_required,
            },
        )
        .await?;
    Ok(())
}

#[cfg(feature = "wasm-canary")]
async fn matched_benchmark(
    cloud: &Cloud,
    runtime: &std::sync::Arc<RuntimeLifecycle>,
    viewer: &FixtureAccount,
    key: &str,
) {
    const WARM: usize = 12;
    const TIMED: usize = 100;
    let native = app(
        Backend::Native(runtime.reader.clone()),
        cloud.users.clone(),
        "vpn",
    );
    let wasm = app(Backend::Wasm(runtime.clone()), cloud.users.clone(), "vpn");
    let path = format!("/_canary/issues/{key}");
    let expected = json!({"key": key, "summary": "Visible generated issue", "resolved": false});
    let mut samples = [Vec::with_capacity(TIMED), Vec::with_capacity(TIMED)];
    for round in 0..(WARM + TIMED) {
        for offset in 0..2 {
            let mode = (round + offset) % 2;
            let selected = if mode == 0 { &native } else { &wasm };
            let started = std::time::Instant::now();
            let response = selected.get(&path).acting_as(viewer).await;
            let nanos = started.elapsed().as_nanos();
            response.assert_ok().assert_exact_json(&expected);
            if round >= WARM {
                samples[mode].push(nanos);
            }
        }
    }
    for (name, values) in ["native", "embedded-typed"].into_iter().zip(&mut samples) {
        values.sort_unstable();
        let pct = |percent: usize| values[(percent * values.len()).div_ceil(100) - 1];
        println!(
            "matched warm {name}: n={} p50={}ns p95={}ns p99={}ns",
            values.len(),
            pct(50),
            pct(95),
            pct(99),
        );
    }
}

#[cfg(feature = "wasm-canary")]
async fn phase_benchmark(
    cloud: &Cloud,
    runtime: &std::sync::Arc<RuntimeLifecycle>,
    viewer: &FixtureAccount,
    key: &str,
) -> Result<()> {
    const WARM: usize = 12;
    const TIMED: usize = 100;
    let sink = std::sync::Arc::new(std::sync::Mutex::new(None));
    let app = build_app(
        Backend::Wasm(runtime.clone()),
        cloud.users.clone(),
        "vpn",
        ProfileSink {
            latest: Some(sink.clone()),
        },
    );
    let path = format!("/_canary/issues/{key}");
    let expected = json!({"key": key, "summary": "Visible generated issue", "resolved": false});
    let labels = [
        "linked lookup",
        "fresh store + scoped lease",
        "instantiate + typed lookup",
        "guest turn without host read",
        "authorized host read",
        "result translation",
        "request remainder",
    ];
    let mut totals = Vec::with_capacity(TIMED);
    let mut nanos: [Vec<u128>; 7] = std::array::from_fn(|_| Vec::with_capacity(TIMED));
    let mut basis_points: [Vec<u128>; 7] = std::array::from_fn(|_| Vec::with_capacity(TIMED));
    for round in 0..(WARM + TIMED) {
        let start = std::time::Instant::now();
        let response = app.get(&path).acting_as(viewer).await;
        let total = start.elapsed().as_nanos();
        response.assert_ok().assert_exact_json(&expected);
        let ([linked, store, instantiate, lookup, typed, host, bytes], response) = sink
            .lock()
            .map_err(|_| anyhow::anyhow!("phase sample unavailable"))?
            .take()
            .context("missing phase sample")?;
        anyhow::ensure!(host > 0 && typed >= host, "invalid nested host timing");
        let sum = linked + store + instantiate + lookup + typed + bytes + response;
        anyhow::ensure!(total >= sum, "overlapping phase timers");
        let parts = [
            linked,
            store,
            instantiate + lookup,
            typed - host,
            host,
            bytes + response,
            total - sum,
        ];
        if round >= WARM {
            totals.push(total);
            for (i, phase) in parts.into_iter().enumerate() {
                nanos[i].push(phase);
                basis_points[i].push(10_000 * phase / total);
            }
        }
    }
    let rank = |percent: usize| (percent * TIMED).div_ceil(100) - 1;
    totals.sort_unstable();
    println!(
        "profiled total: n={TIMED} p50={}ns p95={}ns p99={}ns",
        totals[rank(50)],
        totals[rank(95)],
        totals[rank(99)],
    );
    for (i, label) in labels.into_iter().enumerate() {
        nanos[i].sort_unstable();
        basis_points[i].sort_unstable();
        println!(
            "phase {label}: n={TIMED} p50={}ns p95={}ns p99={}ns median-per-request-share={:.2}%",
            nanos[i][rank(50)],
            nanos[i][rank(95)],
            nanos[i][rank(99)],
            basis_points[i][rank(50)] as f64 / 100.0,
        );
    }
    Ok(())
}

#[cfg(feature = "wasm-canary")]
async fn check_store_budgets(runtime: &RuntimeLifecycle, viewer: i64, key: &str) -> Result<()> {
    use acloud_laravel_projects_read_canary::wasm::{CallBudget, CallProgress};
    use std::{
        sync::Arc,
        time::{Duration, Instant},
    };
    use wasmtime::Trap;

    let wasm = runtime
        .instance
        .get()
        .context("missing authenticated runtime")?;
    let track = Arc::<CallProgress>::default();
    let fuel = wasm
        .read_bounded(
            viewer,
            "vpn",
            key,
            CallBudget {
                fuel: 20_000,
                sample_rounds: 20_000,
                progress: Arc::clone(&track),
                ..CallBudget::default()
            },
        )
        .await
        .err()
        .context("expected finite fuel to trap")?;
    anyhow::ensure!(
        matches!(fuel.downcast_ref::<Trap>(), Some(Trap::OutOfFuel)),
        "{fuel:#}"
    );
    anyhow::ensure!(
        track.read_completed() && track.released(),
        "fuel failed before real data read or leaked caller context"
    );

    let track = Arc::<CallProgress>::default();
    let listener = Arc::clone(&track);
    let cancel = std::thread::spawn(move || {
        let start = Instant::now();
        while !listener.read_completed() && start.elapsed() < Duration::from_secs(3) {
            std::thread::yield_now();
        }
        let query_completed = listener.read_completed();
        listener.cancel();
        query_completed
    });
    let outcome = wasm
        .read_bounded(
            viewer,
            "vpn",
            key,
            CallBudget {
                fuel: 5_000_000_000,
                duration: Duration::from_secs(5),
                sample_rounds: 100_000_000,
                progress: Arc::clone(&track),
            },
        )
        .await;
    anyhow::ensure!(
        cancel.join().unwrap_or(false),
        "cancel was not after real Projects data read"
    );
    let trap = outcome.err().context("cancelled guest completed")?;
    anyhow::ensure!(
        matches!(trap.downcast_ref::<Trap>(), Some(Trap::Interrupt)),
        "{trap:#}"
    );
    anyhow::ensure!(track.released(), "cancelled guest retained caller context");
    let (status, body) = wasm.read(viewer, "vpn", key).await?;
    anyhow::ensure!(status == 200 && body.windows(7).any(|s| s == b"Visible"));
    wasm.verify_memory(viewer, key).await?;
    Ok(())
}
