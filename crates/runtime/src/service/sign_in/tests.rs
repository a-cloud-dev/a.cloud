use super::{
    echo::{WATCHED_BYTES, WATCHED_FOR_A_WORD},
    *,
};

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

const IMAP: (char, &str) = ('<', "* OK ready\r\n");
const SMTP: (char, &str) = ('<', "220 mx\r\n");
const TLS: (char, &str) = ('=', "");
const ASKS_IMAP: [(char, &str); 2] = [('>', "a AUTHENTICATE PLAIN\r\n"), ('<', "+ \r\n")];
const ASKS_SMTP: [(char, &str); 2] = [('>', "AUTH PLAIN\r\n"), ('<', "334 \r\n")];

fn joined(parts: &[&[(char, &'static str)]]) -> Vec<(char, &'static str)> {
    parts.concat()
}

#[test]
fn a_key_answers_the_question_of_a_known_sign_in() {
    let imap = [
        ('>', "a1 CAPABILITY\r\n"),
        ('<', "* CAPABILITY IMAP4rev1 AUTH=PLAIN\r\na1 OK\r\n"),
        ('>', "a2 ID (\"name\" \"a cloud\")\r\n"),
        ('<', "* ID NIL\r\na2 OK\r\n* OK still here\r\n"),
        ('>', "a3 authenticate plain\r\n"),
        ('<', "* OK still here\r\n+ \r\n"),
    ];
    let imap_switched = [
        ('>', "a STARTTLS\r\n"),
        ('<', "a OK go\r\n"),
        TLS,
        ('>', "a CAPABILITY\r\n"),
        ('<', "* CAPABILITY IMAP4rev1\r\na OK\r\n"),
    ];
    let smtp_switched = [
        ('>', "EHLO cloud.example\r\n"),
        ('<', "250-mx\r\n250 STARTTLS\r\n"),
        ('>', "STARTTLS\r\n"),
        ('<', "220 go\r\n"),
        TLS,
        ('>', "EHLO cloud.example\r\n"),
        ('<', "250 AUTH PLAIN\r\n"),
    ];
    let unknown_first = [
        ('<', "220-mx\r\n220 mx\r\n"),
        ('>', "EHLO cloud.example\r\n"),
        ('<', "502 no\r\n"),
        ('>', "HELO cloud.example\r\n"),
        ('<', "250 mx\r\n"),
    ];
    for talk in [
        joined(&[&[TLS, IMAP], &imap]),
        joined(&[&[IMAP], &imap_switched, &ASKS_IMAP]),
        joined(&[&[SMTP], &smtp_switched, &ASKS_SMTP]),
        joined(&[&[TLS], &unknown_first, &ASKS_SMTP]),
    ] {
        assert!(after(&talk).awaits(&plain()), "{talk:?}");
        assert!(!after(&talk).awaits(&SignInForm::Login), "{talk:?}");
    }
    let login = [
        TLS,
        SMTP,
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
fn a_key_is_kept_back_while_any_answer_or_command_is_open() {
    let imap: [&[(char, &str)]; 9] = [
        &[],
        &[IMAP, ('>', "a NOOP\r\n")],
        &[('>', "a NOOP\r\n"), IMAP],
        &[('>', "a AUTHENTICATE PLAIN\r\n"), IMAP, ('<', "a BAD\r\n")],
        &[
            IMAP,
            ('>', "a NOOP\r\na AUTHENTICATE PLAIN\r\n"),
            ('<', "a OK\r\n"),
        ],
        &[IMAP, ('>', "a NOOP\r\n"), ('<', "b OK\r\n")],
        &[IMAP, ('>', "a NOOP\r\n"), ('<', "a OK\r\na OK\r\n")],
        &[IMAP, ('>', "a NOOP\r\n"), ('<', "+ go on\r\n")],
        &[IMAP, ('>', "a STARTTLS\r\n"), TLS],
    ];
    let smtp: [&[(char, &str)]; 9] = [
        &[],
        &[SMTP, ('>', "NOOP\r\n")],
        &[('>', "AUTH PLAIN\r\n"), SMTP],
        &[SMTP, ('>', "NOOP\r\n"), ('<', "250-one\r\n")],
        &[SMTP, ('>', "NOOP\r\n"), ('<', "250 one\r\n250 two\r\n")],
        &[SMTP, ('>', "NOOP\r\nNOOP\r\n"), ('<', "250 \r\n")],
        &[SMTP, ('>', "NOOP\r\n"), ('<', "421 bye\r\n")],
        &[SMTP, ('>', "STARTTLS\r\n"), TLS, ('<', "220 go\r\n")],
        &[
            SMTP,
            ('>', "STARTTLS\r\n"),
            ('<', "220 go\r\n250 more\r\n"),
            TLS,
        ],
    ];

    for (open, asks) in [(imap, ASKS_IMAP), (smtp, ASKS_SMTP)] {
        for before in open {
            for start in [&[][..], &[TLS]] {
                let talk = joined(&[start, before, &asks]);
                assert!(!after(&talk).awaits(&plain()), "{talk:?}");
                let again = joined(&[&talk, &asks]);
                assert!(!after(&again).awaits(&plain()), "{again:?}");
            }
        }
    }
}

#[test]
fn a_key_is_kept_back_where_a_server_could_repeat_or_keep_it() {
    let imap: [&[(char, &str)]; 9] = [
        &[
            ('>', "a LOGIN eve eve\r\n"),
            ('<', "a OK\r\n"),
            ASKS_IMAP[0],
            ASKS_IMAP[1],
        ],
        &[('>', "a APPEND INBOX {24}\r\n"), ('<', "+ go on\r\n")],
        &[('>', "a AUTHENTICATE PLAIN {3}\r\n"), ('<', "+ go on\r\n")],
        &[
            ('>', "a AUTHENTICATE PLAIN\r\nb SELECT x\r\n"),
            ('<', "+ \r\n"),
        ],
        &[ASKS_IMAP[0], ('<', "a NO\r\n"), ASKS_IMAP[0], ASKS_IMAP[1]],
        &[ASKS_IMAP[0], ASKS_IMAP[1], ('<', "* BYE\r\n")],
        &[('>', "a AUTHENTICATE PLAIN\n"), ('<', "+ \r\n")],
        &[
            ('>', " NOOP\r\n"),
            ('<', " OK\r\n"),
            ASKS_IMAP[0],
            ASKS_IMAP[1],
        ],
        &ASKS_SMTP,
    ];
    let smtp: [&[(char, &str)]; 9] = [
        &[('>', "MAIL FROM:<"), ASKS_SMTP[1]],
        &[
            ASKS_SMTP[0],
            ('<', "504 not here\r\n"),
            ASKS_SMTP[0],
            ASKS_SMTP[1],
        ],
        &[ASKS_SMTP[0], ('<', "3345 \r\n")],
        &[ASKS_SMTP[0], ('<', "334 ")],
        &[ASKS_SMTP[0], ASKS_SMTP[1], ('>', "RCPT TO:<")],
        &[ASKS_SMTP[0], ASKS_SMTP[1], ASKS_SMTP[1]],
        &[
            ('>', "RSET\r\n"),
            ('<', "250 \r\n"),
            ASKS_SMTP[0],
            ASKS_SMTP[1],
        ],
        &[
            ('>', "EHLO a\rMAIL\r\n"),
            ('<', "250 \r\n"),
            ASKS_SMTP[0],
            ASKS_SMTP[1],
        ],
        &ASKS_IMAP,
    ];

    for (greeting, talks) in [(IMAP, imap), (SMTP, smtp)] {
        for talk in talks {
            let talk = joined(&[&[TLS, greeting], talk]);
            assert!(!after(&talk).awaits(&plain()), "{talk:?}");
        }
    }
}

#[test]
fn a_key_is_kept_back_from_a_server_that_greets_another_way() {
    for greeting in [
        "* PREAUTH\r\n",
        "* BYE\r\n",
        "+OK\r\n",
        "554 no\r\n",
        "hello\r\n",
    ] {
        for asks in [ASKS_IMAP, ASKS_SMTP] {
            let talk = joined(&[&[TLS, ('<', greeting)], &asks]);
            assert!(!after(&talk).awaits(&plain()), "{talk:?}");
        }
    }
}

#[test]
fn a_key_never_follows_a_user_name_that_is_none() {
    let user = |name: &'static str| {
        let asked = [('>', "AUTH LOGIN\r\n"), ('<', "334 \r\n")];
        joined(&[&[TLS, SMTP], &asked, &[('>', name), ('<', "334 \r\n")]])
    };
    assert!(after(&user("YW5uYQ==\r\n")).awaits(&SignInForm::Login));
    for name in ["\r\n", "*\r\n", "YW4AYQ==\r\n"] {
        assert!(!after(&user(name)).awaits(&SignInForm::Login), "{name:?}");
    }
}

#[test]
fn a_key_goes_out_once_and_not_after_an_endless_line() {
    let start = joined(&[&[TLS, SMTP], &ASKS_SMTP]);
    let mut again = after(&start);
    again.end();
    for (_, text) in ASKS_SMTP {
        again.said(text.as_bytes());
        again.heard(text.as_bytes());
    }
    assert!(!again.awaits(&plain()));

    let mut talk = after(&[TLS, SMTP]);
    talk.said(format!("EHLO {}\r\n", "x".repeat(LONGEST_COMMAND)).as_bytes());
    talk.heard(b"250 \r\n");
    talk.said(ASKS_SMTP[0].1.as_bytes());
    talk.heard(ASKS_SMTP[1].1.as_bytes());
    assert!(!talk.awaits(&plain()));

    let mut talk = after(&[TLS]);
    talk.heard("x".repeat(LONGEST_LINE + 1).as_bytes());
    talk.heard(b"\r\n");
    assert!(!talk.awaits(&plain()));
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

fn heard_in_two(key: &str, told: &str, cut: usize) -> Option<Vec<u8>> {
    let mut echo = Echo::new("YWJj".to_owned(), KeptKey::new(key.to_owned()));
    let (one, two) = told.as_bytes().split_at(cut);
    let first = echo.let_through(one.to_vec())?;
    let second = echo.let_through(two.to_vec())?;
    Some([first, second].concat())
}

#[test]
fn a_short_key_is_noticed_where_it_stands_alone() {
    for told in [
        "535 tiger\r\n",
        "535 no \"tiger\"\r\n",
        "535 a:tiger.\r\n",
        "tiger\r\n",
    ] {
        for cut in 0..told.len() {
            assert_eq!(heard_in_two("tiger", told, cut), None, "{told} {cut}");
        }
    }
    let ordinary = [
        ("tiger", "535 tigers tiger_1 xtiger 1tiger\r\n"),
        ("abc", "535 abc\r\n"),
    ];
    for (key, told) in ordinary {
        for cut in 0..told.len() {
            let heard = heard_in_two(key, told, cut);
            assert_eq!(heard.as_deref(), Some(told.as_bytes()), "{cut}");
        }
    }
}

#[test]
fn a_word_that_is_a_short_key_ends_no_later_answer() {
    let mut echo = Echo::new("YWJj".to_owned(), KeptKey::new("tiger".to_owned()));
    echo.let_through(vec![b'x'; WATCHED_FOR_A_WORD]);

    let later = echo.let_through(b" tiger\r\n".to_vec());

    assert_eq!(later.as_deref(), Some(&b" tiger\r\n"[..]));
}
