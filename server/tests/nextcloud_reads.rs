use crate::support;
use laravel::testing::prelude::*;

#[laravel::test(app = support::app)]
async fn a_client_that_asks_whether_it_reaches_the_server_gets_204(app: Application) {
    for path in ["/index.php/204", "/204"] {
        let answer = app.get(path).await;

        answer.assert_status(204);
        assert_eq!(answer.text(), "");
    }
}
