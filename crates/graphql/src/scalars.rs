use async_graphql::ID;
use uuid::Uuid;

use crate::error::{invalid, GqlResult};

pub fn id_of(uuid: Uuid) -> ID {
    ID(uuid.to_string())
}

/// Parses a GraphQL `ID` into a UUID, reporting the offending field.
pub fn parse_id(id: &ID, field: &str) -> GqlResult<Uuid> {
    Uuid::parse_str(id.as_str()).map_err(|_| invalid(field, "invalid id"))
}

pub fn parse_ids(ids: Option<&[ID]>, field: &str) -> GqlResult<Vec<Uuid>> {
    ids.unwrap_or_default()
        .iter()
        .map(|id| parse_id(id, field))
        .collect()
}

pub type DateTime = chrono::DateTime<chrono::Utc>;
