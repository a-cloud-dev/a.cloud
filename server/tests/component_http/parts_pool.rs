use std::time::Duration;

use acloud_core::Cloud;
use acloud_core::testing::aging::{age_servers, age_signs};
use laravel::Application;

use crate::component_http::part_client::{Client, FIRST, SCANNER, SECOND, Site, WITHDRAWN};
use crate::component_http::pool_work::{in_the_pool, joined, stays};

const HANDED_OVER: Duration = Duration::from_secs(20);
const A_WHILE: Duration = Duration::from_secs(2);

struct Shared {
    site: Site,
    own: Application,
}

impl Shared {
    async fn between(encryption: &'static str, own: &[(&str, &str)]) -> Self {
        let site = Site::open(encryption).await;
        joined(&site.world.app, "").await;
        let own = site.second_node_with(own).await;
        joined(&own, "talk").await;
        Self { site, own }
    }

    fn general(&self) -> &Application {
        &self.site.world.app
    }

    async fn place(&self) {
        let cloud = self.general().resolve::<Cloud>().await;
        in_the_pool(&cloud, SCANNER).await;
        stays(&self.own).await;
        stays(self.general()).await;
    }

    async fn passes(&self, seconds: i64) {
        let cloud = self.general().resolve::<Cloud>().await;
        age_servers(&cloud.db, seconds).await.expect("older");
        age_signs(&cloud.db, seconds).await.expect("older");
    }

    async fn is_open_for_a_while(&self, host: &str) -> bool {
        !self.site.shuts_within(host, A_WHILE).await
    }

    async fn handed_over(&self) -> bool {
        let handed = async {
            while !self.site.is_shut(FIRST).await {
                stays(&self.own).await;
                stays(self.general()).await;
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        };
        tokio::time::timeout(HANDED_OVER, handed).await.is_ok()
    }
}

async fn is_answered(client: &mut Client) {
    assert_eq!(client.ask("echo here").await, "here");
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_pool_holds_the_port_until_it_is_gone_and_again_when_it_is_back() {
    let shared = Shared::between("none", &[]).await;
    let site = &shared.site;
    is_answered(&mut site.connect(FIRST).await).await;

    shared.place().await;
    assert!(shared.handed_over().await, "two servers listen");
    is_answered(&mut site.connect(SECOND).await).await;

    shared.passes(20).await;
    stays(shared.general()).await;
    tokio::time::sleep(A_WHILE).await;
    assert!(site.is_shut(FIRST).await, "a short restart moves nothing");
    shared.passes(11).await;
    stays(shared.general()).await;
    let mut client = site.connect(FIRST).await;
    is_answered(&mut client).await;

    assert!(shared.handed_over().await, "the pool is back");
    assert!(client.is_closed_within(WITHDRAWN).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_port_that_the_pool_cannot_open_is_held_by_the_general_servers() {
    let nothing = [("PLUGIN_TLS_CERT", ""), ("PLUGIN_TLS_KEY", "")];
    let shared = Shared::between("always", &nothing).await;

    shared.place().await;
    for _ in 0..3 {
        stays(&shared.own).await;
        stays(shared.general()).await;
    }

    assert!(shared.is_open_for_a_while(FIRST).await);
    assert!(shared.site.is_shut(SECOND).await);
    is_answered(&mut shared.site.connect(FIRST).await).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_loses_the_right_is_cut_off_also_while_the_port_moves() {
    let shared = Shared::between("always", &[]).await;
    let site = &shared.site;
    let cloud = shared.general().resolve::<Cloud>().await;
    let member = &site.world.member.user;
    let issued = cloud
        .tokens
        .issue_for(member.id, "phone", Some(SCANNER))
        .await;
    let (token, secret) = issued.expect("an app password");
    let mut client = site.connect(FIRST).await;
    let login = format!("login {} {secret}", member.username);
    assert_eq!(client.ask(&login).await, format!("you are {}", member.id));
    assert_eq!(client.ask("stay").await, "staying");

    shared.place().await;
    assert!(shared.handed_over().await);
    is_answered(&mut client).await;
    cloud
        .tokens
        .revoke(member.id, token.id)
        .await
        .expect("revoked");

    assert!(client.is_closed_within(WITHDRAWN).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_of_a_pool_opens_the_ports_of_others_when_it_is_the_only_one() {
    let shared = Shared::between("none", &[]).await;
    stays(&shared.own).await;
    assert!(shared.site.shuts_within(SECOND, HANDED_OVER).await);

    let cloud = shared.general().resolve::<Cloud>().await;
    cloud.servers.leave().await.expect("leave");
    shared.passes(31).await;
    stays(&shared.own).await;

    is_answered(&mut shared.site.connect(SECOND).await).await;
}
