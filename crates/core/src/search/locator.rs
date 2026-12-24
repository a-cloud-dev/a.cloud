use super::Kind;

const SHIFT: u32 = 56;
const DOC_SHIFT: u32 = 48;
const ID_MASK: i64 = (1 << DOC_SHIFT) - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Home = 1,
    Node = 2,
    Space = 3,
    Project = 4,
    Collection = 5,
    Org = 6,
    Doc = 7,
    Mailbox = 9,
    Room = 10,
}

pub const fn locate(place: Place, id: i64) -> i64 {
    ((place as i64) << SHIFT) | (id & ID_MASK)
}

pub const fn document(kind: Kind, id: i64) -> i64 {
    ((Place::Doc as i64) << SHIFT) | ((kind.code() as i64) << DOC_SHIFT) | (id & ID_MASK)
}

pub const fn place_of(locator: i64) -> i64 {
    locator >> SHIFT
}

pub const fn is_document(locator: i64) -> bool {
    place_of(locator) == Place::Doc as i64
}
