//! Analyses of a compiled map that the editor's views, the map's lint and `harness map
//! describe` share: walking the grid, the road networks and water crossings, the routes from
//! each entry, and what each side can see from a point.

pub mod lint;
pub mod network;
pub mod routes;
pub mod walk;
