use acloud_runtime::Val;

use crate::convert::field;

fn only_gets(args: &[Val]) -> bool {
    let Some(request) = args.first() else {
        return false;
    };
    matches!(field(request, "method"), Ok(Val::Enum(method)) if method == "get")
}

pub(crate) fn allows(interface: &str, function: &str, args: &[Val]) -> bool {
    match interface {
        "identity" | "config" | "log" | "directory" | "transactions" => true,
        "authorization" => matches!(
            function,
            "check" | "my-actions" | "grants" | "accessible" | "allowed"
        ),
        "sql" => function == "query",
        "search" => function == "find",
        "secrets" => function == "is-set",
        "blobs" => matches!(function, "get" | "read"),
        "files" => matches!(function, "get" | "children" | "granted" | "open"),
        "collections" => matches!(
            function,
            "all" | "entries" | "categories" | "objects" | "get" | "between" | "changes" | "shares"
        ),
        "scheduling" => matches!(function, "invitations" | "free-busy"),
        "http-client" => function == "send" && only_gets(args),
        _ => false,
    }
}
