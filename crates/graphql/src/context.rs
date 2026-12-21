use application::{Actor, App};
use async_graphql::Context;

use crate::loaders::Loaders;

/// Typed accessors for data attached to every request.
pub trait CtxExt {
    fn app(&self) -> &App;
    fn actor(&self) -> &Actor;
    fn loaders(&self) -> &Loaders;
}

impl CtxExt for Context<'_> {
    fn app(&self) -> &App {
        self.data_unchecked::<App>()
    }

    fn actor(&self) -> &Actor {
        static ANONYMOUS: std::sync::OnceLock<Actor> = std::sync::OnceLock::new();
        self.data_opt::<Actor>()
            .unwrap_or_else(|| ANONYMOUS.get_or_init(Actor::anonymous))
    }

    fn loaders(&self) -> &Loaders {
        self.data_unchecked::<Loaders>()
    }
}
