use super::*;

const KEY: &str = "correct horse battery";

fn plain() -> SignInForm {
    SignInForm::Plain("anna".to_owned())
}

fn after(talk: &[(char, &str)]) -> SignIn {
    let mut sign_in = SignIn::new();
    for (who, text) in talk {
        match who {
            '>' => sign_in.said(text.as_bytes()),
            '<' => sign_in.heard(text.as_bytes()),
            _ => sign_in.encrypted(),
        }
    }
    sign_in
}

#[test]
fn the_answers_are_those_of_the_two_mechanisms() {
    let key = KeptKey::new("pass".to_owned());

    assert_eq!(plain().answer(&key), "AGFubmEAcGFzcw==");
    assert_eq!(SignInForm::Login.answer(&key), "cGFzcw==");
    for user in ["", "an\0na", "anna\r\n", &"a".repeat(321)] {
        assert!(
            !SignInForm::Plain(user.to_owned()).is_sensible(),
            "{user:?}"
        );
    }
    assert!(plain().is_sensible() && SignInForm::Login.is_sensible());
}

#[test]
fn a_key_answers_the_question_of_a_known_sign_in() {
    let imap = [
        ('<', "* OK ready\r\n"),
        ('>', "a1 CAPABILITY\r\n"),
        ('<', "* CAPABILITY IMAP4rev1 AUTH=PLAIN\r\na1 OK\r\n"),
        (
            '>',
            "a2 ID (\"name\" \"a cloud\")\r\na3 authenticate plain\r\n",
        ),
        ('<', "* OK still here\r\n+ \r\n"),
    ];
    let smtp = [
        ('<', "220 mx\r\n"),
        ('>', "EHLO cloud.example\r\n"),
        ('<', "250-mx\r\n250 STARTTLS\r\n"),
        ('>', "STARTTLS\r\n"),
        ('<', "220 go\r\n"),
        ('=', ""),
        ('>', "EHLO cloud.example\r\n"),
        ('<', "250 AUTH PLAIN\r\n"),
        ('>', "AUTH PLAIN\r\n"),
        ('<', "334 \r\n"),
    ];
    let refused_first = [
        ('>', "AUTH LOGIN\r\n"),
        ('<', "504 not here\r\n"),
        ('>', "AUTH PLAIN\r\n"),
        ('<', "334\r\n"),
    ];
    for talk in [&imap[..], &smtp, &refused_first] {
        assert!(after(talk).awaits(&plain()), "{talk:?}");
        assert!(!after(talk).awaits(&SignInForm::Login), "{talk:?}");
    }
    let login = [
        ('>', "AUTH LOGIN\r\n"),
        ('<', "334 VXNlcm5hbWU6\r\n"),
        ('>', "YW5uYQ==\r\n"),
        ('<', "334 UGFzc3dvcmQ6\r\n"),
    ];
    assert!(after(&login).awaits(&SignInForm::Login));
    for shorter in 1..login.len() {
        assert!(!after(&login[..shorter]).awaits(&SignInForm::Login));
        assert!(!after(&login[..shorter]).awaits(&plain()));
    }
}

#[test]
fn a_key_is_kept_back_where_a_server_could_repeat_or_keep_it() {
    let asks = [('>', "AUTH PLAIN\r\n"), ('<', "334 \r\n")];
    let refused: [&[(char, &str)]; 14] = [
        &[],
        &[('>', "AUTH PLAIN\r\n")],
        &[('<', "334 \r\n")],
        &[('>', "AUTH PLAIN\r\n"), ('<', "504 not here\r\n")],
        &[('>', "AUTH PLAIN\r\n"), ('<', "3345 \r\n")],
        &[('>', "AUTH PLAIN\r\n"), ('<', "334 ")],
        &[('>', "MAIL FROM:<"), asks[1]],
        &[
            ('>', "a LOGIN eve eve\r\n"),
            ('<', "a OK\r\n"),
            asks[0],
            asks[1],
        ],
        &[('>', "a APPEND INBOX {24}\r\n"), ('<', "+ go on\r\n")],
        &[('>', "a AUTHENTICATE PLAIN {3}\r\n"), ('<', "+ go on\r\n")],
        &[
            ('>', "a AUTHENTICATE PLAIN\r\nb SELECT x\r\n"),
            ('<', "+ \r\n"),
        ],
        &[asks[0], asks[1], ('>', "RCPT TO:<")],
        &[
            ('>', "RSET\r\n"),
            ('<', "250 \r\n"),
            ('=', ""),
            asks[0],
            asks[1],
        ],
        &[('>', "EHLO a\rMAIL\r\n"), asks[0], asks[1]],
    ];

    for talk in refused {
        assert!(!after(talk).awaits(&plain()), "{talk:?}");
    }
    let mut again = after(&asks);
    again.end();
    asks.iter().for_each(|(_, text)| {
        again.said(text.as_bytes());
        again.heard(text.as_bytes());
    });
    assert!(!again.awaits(&plain()));
    let endless = "x".repeat(LONGEST_LINE + 1);
    assert!(!after(&[('<', &endless), ('<', "\r\n"), asks[0], asks[1]]).awaits(&plain()));
}

fn echo() -> Echo {
    let key = KeptKey::new(KEY.to_owned());
    Echo::new(plain().answer(&key), key)
}

#[test]
fn an_answer_that_repeats_the_key_is_noticed_however_it_is_cut() {
    let sent = plain().answer(&KeptKey::new(KEY.to_owned()));
    for told in [format!("535 no {sent}\r\n"), format!("535 no {KEY}\r\n")] {
        for cut in 1..told.len() {
            let mut echo = echo();
            let (one, two) = told.as_bytes().split_at(cut);
            let first = echo.let_through(one.to_vec()).unwrap_or_default();
            assert!(!first.ends_with(b"c") && !first.ends_with(b"AG"), "{cut}");
            assert!(echo.let_through(two.to_vec()).is_none(), "{cut}");
        }
    }
}

#[test]
fn what_is_not_the_key_comes_through_whole() {
    let mut echo = echo();
    let mut heard = Vec::new();
    for piece in ["a1 OK corr", "ected\r\n", "* 1 FETCH AGF"] {
        heard.extend(echo.let_through(piece.into()).expect("no key"));
    }
    assert_eq!(heard, b"a1 OK corrected\r\n* 1 FETCH ");
    let much = vec![b'x'; WATCHED_BYTES];

    let rest = echo.let_through(much).expect("no key");

    assert!(echo.is_over() && rest.starts_with(b"AGFxx"));
    assert_eq!(rest.len(), WATCHED_BYTES + 3);
}

#[test]
fn a_short_key_ends_no_ordinary_answer() {
    let mut echo = Echo::new("YWJj".to_owned(), KeptKey::new("abc".to_owned()));

    assert_eq!(echo.let_through(b"abc".to_vec()).expect("no key"), b"abc");
}
