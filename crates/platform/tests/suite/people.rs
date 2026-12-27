use acloud_platform::Host;
use acloud_rights::resources::{Grantee, MAX_PEOPLE, PeopleAsked, PeoplePage, PersonActions};
use acloud_rights::{Call as Invocation, Error as CapabilityError, Principal};

use crate::everyone::set_disabled;
use crate::harness::{Env, NOTES};
use crate::lists::{acting, generated, sees};

fn asked<'a>(id: &'a str, action: Option<&'a str>) -> PeopleAsked<'a> {
    PeopleAsked {
        kind: "page",
        id,
        action,
        after: None,
        limit: MAX_PEOPLE,
    }
}

fn in_a_job(by: &Invocation) -> Invocation {
    Invocation {
        principal: Principal::Service(NOTES.to_owned()),
        ..by.clone()
    }
}

async fn paged(
    capabilities: &Host,
    by: &Invocation,
    question: PeopleAsked<'_>,
) -> Result<Vec<PersonActions>, CapabilityError> {
    let mut found = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let page = capabilities
            .resources
            .people_of(
                by,
                PeopleAsked {
                    after: after.as_deref(),
                    limit: 1,
                    ..question
                },
            )
            .await?;
        assert!(page.people.len() <= 1);
        found.extend(page.people);
        after = page.next;
        if after.is_none() {
            return Ok(found);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_people_of_a_thing_are_exactly_those_whose_own_check_allows_it() {
    let world = generated().await;
    let mut checked = Vec::new();
    for user in &world.people {
        checked.push((*user, world.checked(*user).await));
    }
    let job = in_a_job(&acting(&world.env, world.env.ada, "main"));
    let mut named = 0;
    for id in checked[0].1.keys() {
        let expected: Vec<PersonActions> = checked
            .iter()
            .filter(|(_, theirs)| sees(&theirs[id]))
            .map(|(user, theirs)| PersonActions {
                person: user.to_string(),
                actions: theirs[id].clone(),
            })
            .collect();
        let capabilities = world.capabilities();
        let everyone = paged(capabilities, &job, asked(id, None)).await.unwrap();
        assert_eq!(everyone, expected, "{id}");
        let readers = capabilities
            .resources
            .people_of(&job, asked(id, Some("read")))
            .await
            .unwrap();
        let may_read = |one: &&PersonActions| one.actions.iter().any(|held| held == "read");
        let reading: Vec<PersonActions> = expected.iter().filter(may_read).cloned().collect();
        assert_eq!(readers.people, reading, "{id}");
        for (user, theirs) in &checked {
            let by = acting(&world.env, *user, "main");
            let answer = capabilities.resources.people_of(&by, asked(id, None)).await;
            if !sees(&theirs[id]) {
                assert!(matches!(answer, Err(CapabilityError::NotFound)), "{id}");
            } else {
                assert_eq!(answer.unwrap().people, expected, "{id}");
            }
        }
        named += expected.len();
    }
    assert!(named > 20, "the generated mix names too few: {named}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thing_for_everyone_names_every_enabled_person_and_an_unknown_one_nobody() {
    let env = Env::new().await;
    let by = acting(&env, env.ada, "main");
    let job = in_a_job(&by);
    let capabilities = &env.capabilities;
    capabilities
        .resources
        .register(&by, "page", "open")
        .await
        .unwrap();
    let read = ["read".to_owned()];
    capabilities
        .resources
        .share(&by, "page", "open", Grantee::Everyone, &read)
        .await
        .unwrap();
    let names = |page: PeoplePage| -> Vec<String> {
        page.people.into_iter().map(|one| one.person).collect()
    };
    let question = asked("open", Some("read"));

    let all = names(
        capabilities
            .resources
            .people_of(&job, question)
            .await
            .unwrap(),
    );
    set_disabled(&env, true).await;
    let enabled = names(
        capabilities
            .resources
            .people_of(&job, question)
            .await
            .unwrap(),
    );

    assert!(all.contains(&env.bob.to_string()), "{all:?}");
    assert!(!enabled.contains(&env.bob.to_string()), "{enabled:?}");
    assert!(enabled.contains(&env.ada.to_string()), "{enabled:?}");
    for by in [&by, &job] {
        let unknown = capabilities
            .resources
            .people_of(by, asked("nothing", None))
            .await;
        assert!(matches!(unknown, Err(CapabilityError::NotFound)));
    }
    let too_many = PeopleAsked {
        limit: MAX_PEOPLE + 1,
        ..question
    };
    assert!(
        capabilities
            .resources
            .people_of(&job, too_many)
            .await
            .is_err()
    );
    let undeclared = capabilities
        .resources
        .people_of(&job, asked("open", Some("fly")))
        .await;
    assert!(matches!(undeclared, Err(CapabilityError::Invalid(_))));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_asks_for_the_people_through_its_interface() {
    let env = Env::new().await;
    let (ada, bob) = (env.ada.to_string(), env.bob.to_string());
    let ask: &[&str] = &["people", "page", "p1", "read", "", "1"];

    let lines = env
        .notes(&[
            &["register", "page", "p1"],
            &["grant", "page", "p1", &bob, "read"],
            ask,
            &["people", "page", "p1", "", &ada, "10"],
        ])
        .await;
    let stranger = env
        .run(
            NOTES,
            env.bob,
            "main",
            &[&["people", "page", "p2", "", "", "10"]],
        )
        .await;

    assert_eq!(lines[2], format!("ok:{ada}=share,read,write,delete|{ada}"));
    assert_eq!(lines[3], format!("ok:{bob}=read|"));
    assert!(stranger[0].starts_with("err:not-found"), "{stranger:?}");
}
