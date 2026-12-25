use std::{
    collections::{HashMap, HashSet},
    net::{IpAddr, SocketAddr},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use acloud_runtime::*;
use async_trait::async_trait;
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    net::TcpStream,
    sync::Semaphore,
};
use tokio_rustls::{
    TlsConnector,
    rustls::{
        ClientConfig, RootCertStore, ServerConfig, crypto::aws_lc_rs, pki_types::PrivatePkcs8KeyDer,
    },
};

use super::guest;
use crate::world::World;

pub const PATIENCE: Duration = Duration::from_secs(20);

pub struct TestHost {
    pub gone: Mutex<HashSet<i64>>,
    pub is_closed_house: AtomicBool,
    pub sign_ins: Semaphore,
    pub asked: Mutex<Vec<String>>,
    pub routes: Mutex<HashMap<String, Vec<SocketAddr>>>,
    pub on_the_way: Arc<AtomicUsize>,
    trusted: Arc<ClientConfig>,
}

struct OnTheWay(Arc<AtomicUsize>);

impl OnTheWay {
    fn new(count: &Arc<AtomicUsize>) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Self(count.clone())
    }
}

impl Drop for OnTheWay {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

#[async_trait]
impl ServiceHost for TestHost {
    async fn step(
        &self,
        name: &str,
        input: Vec<u8>,
        by: Option<&Guest>,
    ) -> std::result::Result<Vec<u8>, String> {
        self.asked.lock().unwrap().push(name.to_owned());
        let person = by.and_then(|guest| guest.person.as_ref());
        match name {
            "who" => Ok(person.map_or("nobody", |found| &found.id).into()),
            "upper" => Ok(input.to_ascii_uppercase()),
            "slow" => {
                tokio::time::sleep(Duration::from_millis(300)).await;
                Ok(input)
            }
            "lost" => panic!("the step is lost"),
            _ => Err(format!("no step is called {name}")),
        }
    }

    async fn sign_in(&self, name: &str, password: &str, _: IpAddr) -> Option<Person> {
        self.asked.lock().unwrap().push(format!("login {name}"));
        let _turn = self.sign_ins.acquire().await;
        (password == "right").then(|| Person {
            id: name.into(),
            proof: name.len() as i64,
        })
    }

    async fn unwelcome(&self, guests: &[Guest]) -> std::result::Result<Vec<u64>, String> {
        let is_closed = self.is_closed_house.load(Ordering::SeqCst);
        let gone = self.gone.lock().unwrap();
        let is_gone = |guest: &&Guest| {
            is_closed
                || guest
                    .target
                    .as_ref()
                    .is_some_and(|target| !self.leads_to(&target.host))
                || guest
                    .person
                    .as_ref()
                    .is_some_and(|p| gone.contains(&p.proof))
        };
        Ok(guests
            .iter()
            .filter(is_gone)
            .map(|g| g.connection)
            .collect())
    }

    async fn route(&self, target: &Target) -> std::result::Result<Route, Failure> {
        assert_ne!(target.host, "lost.test", "the route is lost");
        self.asked.lock().unwrap().push(target.host.clone());
        if target.host == "slow.test" {
            let _way = OnTheWay::new(&self.on_the_way);
            std::future::pending::<()>().await;
        }
        let routes = self.routes.lock().unwrap();
        let addresses = routes.get(&target.host).ok_or(Failure::Denied)?;
        Ok(Route {
            addresses: addresses.clone(),
            server_name: target.host.clone(),
        })
    }

    fn trusted(&self) -> std::result::Result<Arc<ClientConfig>, String> {
        Ok(self.trusted.clone())
    }

    async fn look_up(
        &self,
        _: LookupKind,
        name: &str,
    ) -> std::result::Result<Option<Finding>, Failure> {
        self.asked.lock().unwrap().push(name.to_owned());
        match name {
            "example.test" => Ok(Some(Finding {
                records: Records::Names(vec!["192.0.2.7".to_owned()]),
                ttl: 60,
                is_authentic: false,
            })),
            "slow.test" => std::future::pending().await,
            "lost.test" => panic!("the lookup is lost"),
            "broken.test" => Err(Failure::Unavailable("no server answers".to_owned())),
            _ => Ok(None),
        }
    }
}

impl TestHost {
    fn leads_to(&self, host: &str) -> bool {
        self.routes.lock().unwrap().contains_key(host)
    }

    pub fn leads(&self, host: &str, addresses: &[SocketAddr]) {
        let mut routes = self.routes.lock().unwrap();
        routes.insert(host.to_owned(), addresses.to_vec());
    }
}

pub struct TestCertificate {
    pub server: Arc<ServerConfig>,
    pub client: Arc<ClientConfig>,
}

impl TestCertificate {
    fn new() -> Self {
        let made = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).unwrap();
        let certificate = made.cert.der().clone();
        let key = PrivatePkcs8KeyDer::from(made.signing_key.serialize_der());
        let provider = Arc::new(aws_lc_rs::default_provider());
        let mut roots = RootCertStore::empty();
        roots.add(certificate.clone()).unwrap();
        Self {
            server: Arc::new(
                ServerConfig::builder_with_provider(provider.clone())
                    .with_safe_default_protocol_versions()
                    .unwrap()
                    .with_no_client_auth()
                    .with_single_cert(vec![certificate], key.into())
                    .unwrap(),
            ),
            client: Arc::new(
                ClientConfig::builder_with_provider(provider)
                    .with_safe_default_protocol_versions()
                    .unwrap()
                    .with_root_certificates(roots)
                    .with_no_client_auth(),
            ),
        }
    }
}

impl Certificates for TestCertificate {
    fn current(&self) -> Option<Arc<ServerConfig>> {
        Some(self.server.clone())
    }
}

pub struct House {
    pub world: Arc<World>,
    pub service: Service,
    pub certificate: Arc<TestCertificate>,
    pub host: Arc<TestHost>,
}

impl House {
    pub async fn review(&self) {
        for audience in self.service.audiences() {
            let unwelcome = self.host.unwelcome(audience.guests()).await.unwrap();
            for guest in audience.guests() {
                if unwelcome.contains(&guest.connection) {
                    audience.cut(guest);
                }
            }
        }
    }
}

fn port(name: &str, is_secure: bool) -> ServicePort {
    ServicePort {
        name: name.to_owned(),
        address: "127.0.0.1:0".parse().unwrap(),
        is_secure,
    }
}

fn spec(
    limits: ServiceLimits,
    host: &Arc<TestHost>,
    certificate: &Arc<TestCertificate>,
) -> ServiceSpec {
    ServiceSpec {
        ports: vec![port("plain", false), port("closed", true)],
        limits,
        host: host.clone(),
        certificates: certificate.clone(),
    }
}

impl House {
    pub async fn open(limits: ServiceLimits) -> Self {
        Self::of(guest::part(), limits).await
    }

    pub async fn of(part: &[u8], limits: ServiceLimits) -> Self {
        Self::within(World::default().await, part, limits).await
    }

    pub async fn within(world: Arc<World>, part: &[u8], limits: ServiceLimits) -> Self {
        world.prepare("one", &[("shop", part)], &[]).await.unwrap();
        let certificate = Arc::new(TestCertificate::new());
        let host = Arc::new(TestHost {
            gone: Mutex::default(),
            is_closed_house: AtomicBool::new(false),
            sign_ins: Semaphore::new(100),
            asked: Mutex::default(),
            routes: Mutex::default(),
            on_the_way: Arc::default(),
            trusted: certificate.client.clone(),
        });
        let spec = spec(limits, &host, &certificate);
        let service = world
            .runtime
            .start_service(&GenerationId::new("one"), &PluginId::new("shop"), spec)
            .await
            .unwrap();
        Self {
            world,
            service,
            certificate,
            host,
        }
    }

    pub async fn replace(&self, part: &[u8], grace: Duration) -> acloud_runtime::Result<()> {
        let plugins: &[(&str, &[u8])] = &[("shop", part)];
        self.world.prepare("two", plugins, &[]).await.unwrap();
        let next = Replacement {
            limits: ServiceLimits::default(),
            host: self.host.clone(),
            grace,
        };
        let (generation, plugin) = (GenerationId::new("two"), PluginId::new("shop"));
        self.world
            .runtime
            .replace_service(&self.service, &generation, &plugin, next)
            .await
    }

    pub async fn one_more(&self, limits: ServiceLimits) -> acloud_runtime::Result<Service> {
        let spec = spec(limits, &self.host, &self.certificate);
        self.world
            .runtime
            .start_service(&GenerationId::new("one"), &PluginId::new("shop"), spec)
            .await
    }

    pub async fn until(&self, what: impl Fn(&ServiceState) -> bool) -> ServiceState {
        tokio::time::timeout(PATIENCE, async {
            loop {
                let state = self.service.state();
                if what(&state) {
                    return state;
                }
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("the part stays {:?}", self.service.state()))
    }

    pub async fn dial(&self) -> TcpStream {
        self.until(|state| *state == ServiceState::Running).await;
        TcpStream::connect(self.service.addresses()[0])
            .await
            .unwrap()
    }

    pub async fn enter(&self) -> Client<TcpStream> {
        let mut client = Client::new(self.dial().await);
        assert_eq!(client.hear().await, "hello 127.0.0.1 on plain");
        client
    }

    pub async fn enter_encrypted(&self) -> Client<impl AsyncRead + AsyncWrite + Unpin + use<>> {
        self.until(|state| *state == ServiceState::Running).await;
        let plain = TcpStream::connect(self.service.addresses()[1]);
        let mut client = self.encrypt(plain.await.unwrap()).await;
        assert_eq!(client.hear().await, "hello 127.0.0.1 on closed");
        client
    }

    pub async fn encrypt(
        &self,
        plain: TcpStream,
    ) -> Client<impl AsyncRead + AsyncWrite + Unpin + use<>> {
        let connector = TlsConnector::from(self.certificate.client.clone());
        let shaking = connector.connect("localhost".try_into().unwrap(), plain);
        let secured = tokio::time::timeout(PATIENCE, shaking).await.unwrap();
        Client::new(secured.unwrap())
    }
}

pub struct Client<S>(BufReader<S>);

impl<S: AsyncRead + AsyncWrite + Unpin> Client<S> {
    pub fn new(stream: S) -> Self {
        Self(BufReader::new(stream))
    }

    pub async fn say(&mut self, text: &str) {
        self.send(format!("{text}\n").as_bytes()).await;
    }

    pub async fn send(&mut self, bytes: &[u8]) {
        self.0.write_all(bytes).await.unwrap();
        self.0.flush().await.unwrap();
    }

    pub async fn hear(&mut self) -> String {
        let mut line = String::new();
        let heard = tokio::time::timeout(PATIENCE, self.0.read_line(&mut line)).await;
        heard.expect("nothing was said").unwrap();
        line.trim_end().to_owned()
    }

    pub async fn ask(&mut self, text: &str) -> String {
        self.say(text).await;
        self.hear().await
    }

    pub async fn take(&mut self, count: usize) -> Vec<u8> {
        let mut bytes = vec![0; count];
        let taken = tokio::time::timeout(PATIENCE, self.0.read_exact(&mut bytes)).await;
        taken.expect("too few bytes came").unwrap();
        bytes
    }

    pub async fn still_answers(&mut self, text: &str) -> bool {
        let line = format!("{text}\n");
        let mut answer = String::new();
        self.0.write_all(line.as_bytes()).await.is_ok()
            && self
                .0
                .read_line(&mut answer)
                .await
                .is_ok_and(|length| length > 0)
    }

    pub async fn is_closed_within(&mut self, time: Duration) -> bool {
        let mut rest = Vec::new();
        tokio::time::timeout(time, self.0.read_to_end(&mut rest))
            .await
            .is_ok()
    }

    pub fn into_inner(self) -> S {
        self.0.into_inner()
    }
}
