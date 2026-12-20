const MAX_FRAME: usize = 2 * 1024 * 1024;
const MAX_PRESENCE: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Room {
    pub workspace: i64,
    pub node: i64,
    pub generation: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    View,
    Edit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Access {
    pub room: Room,
    pub user: i64,
    pub role: Role,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Frame {
    Mutation,
    Presence,
    Ack,
    Ping,
    Images,
    Unsupported,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    Close,
    ReadOnly,
    Protocol,
    TooLarge,
}

#[must_use]
pub fn accepts_origin(configured: &str, headers: &[&str]) -> bool {
    !configured.is_empty() && configured != "null" && headers == [configured]
}

pub fn receive(
    attached: Access,
    fresh: Option<Access>,
    frame: Frame,
    decoded_bytes: usize,
) -> Result<(), Refusal> {
    if fresh != Some(attached) {
        return Err(Refusal::Close);
    }
    let limit = if frame == Frame::Presence {
        MAX_PRESENCE
    } else {
        MAX_FRAME
    };
    if decoded_bytes == 0 || decoded_bytes > limit {
        return Err(Refusal::TooLarge);
    }
    match (attached.role, frame) {
        (_, Frame::Unsupported) => Err(Refusal::Protocol),
        (Role::View, Frame::Mutation) => Err(Refusal::ReadOnly),
        _ => Ok(()),
    }
}

#[must_use]
pub fn can_deliver(attached: Access, fresh: Option<Access>) -> bool {
    fresh == Some(attached)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWER: Access = Access {
        room: Room {
            workspace: 4,
            node: 21,
            generation: 1,
        },
        user: 9,
        role: Role::View,
    };
    const EDITOR: Access = Access {
        role: Role::Edit,
        ..VIEWER
    };

    #[test]
    fn exact_origin_requires_one_non_opaque_header() {
        let own = "https://cloud.example";
        assert!(accepts_origin(own, &[own]));
        assert!(!accepts_origin(own, &[]));
        assert!(!accepts_origin(own, &[own, own]));
        assert!(!accepts_origin(own, &["https://cloud.example.bad.test"]));
        assert!(!accepts_origin(own, &["null"]));
        assert!(!accepts_origin("null", &["null"]));
    }

    #[test]
    fn edit_role_cannot_be_claimed_in_a_frame() {
        assert_eq!(
            receive(VIEWER, Some(VIEWER), Frame::Mutation, 20),
            Err(Refusal::ReadOnly)
        );
        assert_eq!(receive(VIEWER, Some(VIEWER), Frame::Presence, 20), Ok(()));
        assert_eq!(receive(EDITOR, Some(EDITOR), Frame::Mutation, 20), Ok(()));
        assert_eq!(
            receive(EDITOR, Some(VIEWER), Frame::Mutation, 20),
            Err(Refusal::Close)
        );
        assert!(!can_deliver(EDITOR, Some(VIEWER)));
        assert!(!can_deliver(VIEWER, None));
    }

    #[test]
    fn room_and_principal_are_not_just_a_drive_id() {
        for other in [
            Access {
                room: Room {
                    workspace: 5,
                    ..VIEWER.room
                },
                ..VIEWER
            },
            Access {
                room: Room {
                    node: 22,
                    ..VIEWER.room
                },
                ..VIEWER
            },
            Access {
                room: Room {
                    generation: 2,
                    ..VIEWER.room
                },
                ..VIEWER
            },
            Access { user: 8, ..VIEWER },
        ] {
            assert_eq!(
                receive(VIEWER, Some(other), Frame::Ack, 10),
                Err(Refusal::Close)
            );
            assert!(!can_deliver(VIEWER, Some(other)));
        }
        assert!(can_deliver(VIEWER, Some(VIEWER)));
    }

    #[test]
    fn presence_has_a_separate_budget_and_unsupported_frames_are_denied() {
        assert_eq!(
            receive(EDITOR, Some(EDITOR), Frame::Presence, MAX_PRESENCE + 1),
            Err(Refusal::TooLarge)
        );
        assert_eq!(
            receive(EDITOR, Some(EDITOR), Frame::Mutation, MAX_PRESENCE + 1),
            Ok(())
        );
        assert_eq!(
            receive(EDITOR, Some(EDITOR), Frame::Mutation, MAX_FRAME + 1),
            Err(Refusal::TooLarge)
        );
        assert_eq!(
            receive(EDITOR, Some(EDITOR), Frame::Unsupported, 3),
            Err(Refusal::Protocol)
        );
    }
}
