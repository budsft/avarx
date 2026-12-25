//! Loads what is on a map, has it laid out, and stores where everything is.

use std::collections::{HashMap, HashSet};

use super::{
    Tx,
    layout::{Name, Place, Region, arrange},
};
use crate::error::{Error, Result};

/// Lays out the map again. `moved` are places that have changed their region
/// since the last time.
pub async fn lay_out(tx: &mut Tx, project_id: i64, moved: &HashSet<i64>) -> Result<()> {
    let regions: Vec<(i64, f64, f64, f64)> = sqlx::query_as(
        "SELECT id, x, y, r FROM regions WHERE project_id = ?1
                AND EXISTS (SELECT 1 FROM nodes WHERE region_id = regions.id) ORDER BY id",
    )
    .bind(project_id)
    .fetch_all(&mut **tx)
    .await?;
    type Node = (i64, Option<i64>, Option<i64>, i64, f64, f64, f64);
    // Files by their path, so that the picture does not depend on the order in
    // which they were added. A class comes before its methods.
    let nodes: Vec<Node> = sqlx::query_as(
        "SELECT id, parent_id, region_id, lines, x, y, r FROM nodes WHERE project_id = ?1
          ORDER BY region_id IS NULL, key",
    )
    .bind(project_id)
    .fetch_all(&mut **tx)
    .await?;
    let links: Vec<(i64, i64)> =
        sqlx::query_as("SELECT from_id, to_id FROM links WHERE project_id = ?1 ORDER BY from_id, to_id")
            .bind(project_id)
            .fetch_all(&mut **tx)
            .await?;

    let region_index: HashMap<i64, usize> =
        regions.iter().enumerate().map(|(index, (id, ..))| (*id, index)).collect();
    let mut region_bodies: Vec<_> = regions
        .iter()
        .map(|(_, x, y, r)| Region { at: (*r > 0.0).then_some((*x, *y)), ..Region::default() })
        .collect();

    let mut place_ids = Vec::new();
    let mut places = Vec::new();
    // Where each node is: its place, and its position among the names there.
    let mut found: HashMap<i64, (usize, Option<usize>)> = HashMap::new();
    let mut name_ids: Vec<Vec<i64>> = Vec::new();
    // Without a scan, nobody has counted the lines. Those have a usual size.
    let counted =
        |lines: i64, usual| if lines == 0 { usual } else { u32::try_from(lines).unwrap_or(usual) };
    for (id, parent, region, lines, x, y, r) in &nodes {
        if let Some(region) = region.and_then(|region| region_index.get(&region)) {
            found.insert(*id, (places.len(), None));
            place_ids.push(*id);
            name_ids.push(Vec::new());
            let at = (*r > 0.0).then(|| (*x, *y, !moved.contains(id)));
            let lines = counted(*lines, 60);
            places.push(Place { region: *region, lines, at, ..Place::default() });
        } else if let Some((place, class)) = parent.and_then(|parent| found.get(&parent)).copied() {
            found.insert(*id, (place, Some(places[place].names.len())));
            name_ids[place].push(*id);
            let lines = counted(*lines, 12);
            places[place].names.push(Name { lines, parent: class, ..Name::default() });
        }
    }
    let mut joined: Vec<_> = links
        .iter()
        .filter_map(|(from, to)| Some((found.get(from)?.0, found.get(to)?.0)))
        .filter(|(from, to)| from != to)
        .collect();
    joined.sort_unstable();
    joined.dedup();

    let (region_bodies, places) = tokio::task::spawn_blocking(move || {
        arrange(&mut region_bodies, &mut places, &joined);
        (region_bodies, places)
    })
    .await
    .map_err(|error| Error::internal("the layout of a map failed", error))?;

    let round = |value: f64| (value * 100.0).round() / 100.0;
    let row = |id: i64, x: f64, y: f64, r: f64| (id, round(x), round(y), round(r));
    let region_rows: Vec<_> = regions
        .iter()
        .zip(&region_bodies)
        .map(|((id, ..), body)| row(*id, body.place.x, body.place.y, body.place.r))
        .collect();
    let mut node_rows = Vec::with_capacity(nodes.len());
    for ((place, id), names) in places.iter().zip(&place_ids).zip(&name_ids) {
        node_rows.push(row(*id, place.place.x, place.place.y, place.place.r));
        for (name, id) in place.names.iter().zip(names) {
            node_rows.push(row(*id, name.place.x, name.place.y, name.place.r));
        }
    }
    sqlx::query(
        "UPDATE regions SET x = new.x, y = new.y, r = new.r
           FROM (SELECT value->>0 AS id, value->>1 AS x, value->>2 AS y, value->>3 AS r FROM json_each(?1)) new
          WHERE regions.id = new.id",
    )
    .bind(serde_json::to_string(&region_rows)?)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE nodes SET x = new.x, y = new.y, r = new.r
           FROM (SELECT value->>0 AS id, value->>1 AS x, value->>2 AS y, value->>3 AS r FROM json_each(?1)) new
          WHERE nodes.id = new.id",
    )
    .bind(serde_json::to_string(&node_rows)?)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
