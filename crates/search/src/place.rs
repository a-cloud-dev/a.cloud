use crate::Ref;

const SHIFT: u32 = 56;
const DOC_SHIFT: u32 = 48;
const ID_MASK: i64 = (1 << DOC_SHIFT) - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Home = 1,
    Node = 2,
    Org = 6,
    Doc = 7,
    Person = 9,
}

pub const fn locate(place: Place, id: i64) -> i64 {
    ((place as i64) << SHIFT) | (id & ID_MASK)
}

pub const fn document(of: Ref) -> i64 {
    ((Place::Doc as i64) << SHIFT) | ((of.kind.code() as i64) << DOC_SHIFT) | (of.id & ID_MASK)
}
