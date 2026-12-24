use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn a_password_made_for_the_app_opens_its_paths() {
    let doors = doors().await;
    let cloud = doors.world.app.resolve::<Cloud>().await;
    let member = &doors.world.member;
    let issued = cloud
        .tokens
        .issue_for(member.user.id, "phone", Some(PLUGIN));
    let (_, secret) = issued.await.expect("a password for the app");
    let own = basic(member, &secret);

    let path = format!("{SYNC}/a/");
    let headers = [("authorization", own.as_str())];
    let answered = doors.send("PROPFIND", &path, &headers, Vec::new()).await;

    assert_eq!(answered.status, 207, "{}", answered.body);
}
