/// Where one queue entry came from (phase 25/D18 autoplay), 1:1 with
/// [`app_core::QueueOrigin`] — what the queue page's "Recommended" sub-heading keys off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QueueOrigin {
    #[default]
    Context,
    User,
    Autoplay,
}

impl From<app_core::QueueOrigin> for QueueOrigin {
    fn from(origin: app_core::QueueOrigin) -> Self {
        match origin {
            app_core::QueueOrigin::Context => Self::Context,
            app_core::QueueOrigin::User => Self::User,
            app_core::QueueOrigin::Autoplay => Self::Autoplay,
        }
    }
}

impl From<QueueOrigin> for app_core::QueueOrigin {
    fn from(origin: QueueOrigin) -> Self {
        match origin {
            QueueOrigin::Context => Self::Context,
            QueueOrigin::User => Self::User,
            QueueOrigin::Autoplay => Self::Autoplay,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_origin_round_trips() {
        for origin in [
            app_core::QueueOrigin::Context,
            app_core::QueueOrigin::User,
            app_core::QueueOrigin::Autoplay,
        ] {
            let dto: QueueOrigin = origin.into();
            assert_eq!(app_core::QueueOrigin::from(dto), origin);
        }
    }
}
