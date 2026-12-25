//! Decides where everything lies on a map. The same project always gives the
//! same map, and a changed one starts from where things were, so that people
//! find them again.

use std::collections::HashMap;

use super::pack::{Circle, enclose, pack};

/// Room between two files, and between two regions.
const FILE_GAP: f64 = 15.0;
const REGION_GAP: f64 = 58.0;
/// Room between the files of a region and its edge.
const REGION_EDGE: f64 = 24.0;

#[derive(Debug, Default)]
pub struct Region {
    pub at: Option<(f64, f64)>,
    pub place: Circle,
}

#[derive(Debug, Default)]
pub struct Place {
    /// Index of its region.
    pub region: usize,
    pub lines: u32,
    /// Where it was. The third part is false when it was in another region.
    pub at: Option<(f64, f64, bool)>,
    pub names: Vec<Name>,
    /// On the map.
    pub place: Circle,
}

#[derive(Debug, Default)]
pub struct Name {
    pub lines: u32,
    /// Index of the class it belongs to, among the names of the same file.
    pub parent: Option<usize>,
    /// From the middle of its file.
    pub place: Circle,
}

/// Two bodies that want to be close.
#[derive(Debug, Clone, Copy)]
struct Spring {
    a: usize,
    b: usize,
    weight: f64,
}

/// Lays out the map. `links` join places by index.
pub fn arrange(regions: &mut [Region], places: &mut [Place], links: &[(usize, usize)]) {
    for place in places.iter_mut() {
        place.place.r = arrange_names(place);
    }
    // Everything uses the error type. Such a link should not pull as hard.
    let mut degree = vec![0_u32; places.len()];
    for (a, b) in links {
        degree[*a] += 1;
        degree[*b] += 1;
    }
    let pull = |a: usize, b: usize| 1.0 / f64::from(degree[a].min(degree[b]).max(1)).sqrt();

    let mut members = vec![Vec::new(); regions.len()];
    for (index, place) in places.iter().enumerate() {
        members[place.region].push(index);
    }
    for (index, region) in regions.iter_mut().enumerate() {
        region.place = arrange_region(places, &members[index], links, &pull, &mut region.at);
    }

    let mut between: HashMap<(usize, usize), f64> = HashMap::new();
    for (a, b) in links {
        let (from, to) = (places[*a].region, places[*b].region);
        if from != to {
            *between.entry((from.min(to), from.max(to))).or_default() += pull(*a, *b);
        }
    }
    arrange_regions(regions, &between);

    // Everything was laid out around the middle of its region until now.
    let known: Vec<_> =
        members.iter().map(|members| members.iter().any(|index| places[*index].at.is_some())).collect();
    turn_regions(regions, places, &members, links, &known);
    for place in places {
        place.place.x += regions[place.region].place.x;
        place.place.y += regions[place.region].place.y;
    }
}

/// Packs the names of a file into it and gives the radius it needs.
fn arrange_names(place: &mut Place) -> f64 {
    let own = |lines: u32| (2.4 + 0.42 * f64::from(lines).sqrt()).min(9.0);
    let mut children: HashMap<usize, Vec<usize>> = HashMap::new();
    for (index, name) in place.names.iter().enumerate() {
        if let Some(parent) = name.parent {
            children.entry(parent).or_default().push(index);
        }
    }
    let mut radii = vec![0.0; place.names.len()];
    let mut inside = vec![(0.0, 0.0); place.names.len()];
    for (index, name) in place.names.iter().enumerate() {
        radii[index] = own(name.lines);
        if let Some(children) = children.get(&index) {
            // The first one is the class itself, in the middle of its methods.
            let mut circles = vec![Circle::new(4.0)];
            circles
                .extend(children.iter().map(|child| Circle::new(own(place.names[*child].lines) + 0.8)));
            radii[index] = pack(&mut circles) + 1.6;
            for (child, circle) in children.iter().zip(&circles[1..]) {
                inside[*child] = (circle.x, circle.y);
            }
        }
    }
    let mut order: Vec<_> =
        (0..place.names.len()).filter(|one| place.names[*one].parent.is_none()).collect();
    // Big ones in the middle.
    order.sort_by(|a, b| radii[*b].total_cmp(&radii[*a]).then(a.cmp(b)));
    let mut circles: Vec<_> = order.iter().map(|index| Circle::new(radii[*index] + 1.1)).collect();
    let packed = pack(&mut circles);
    for (index, circle) in order.iter().zip(&circles) {
        place.names[*index].place = Circle { r: radii[*index], ..*circle };
    }
    for index in 0..place.names.len() {
        if let Some(parent) = place.names[index].parent {
            let around = place.names[parent].place;
            let (x, y) = inside[index];
            place.names[index].place =
                Circle { x: around.x + x, y: around.y + y, r: own(place.names[index].lines) };
        }
    }
    let by_size = 8.0 + 0.5 * f64::from(place.lines).sqrt();
    by_size.min(40.0).max(if packed > 0.0 { packed + 3.5 } else { 0.0 })
}

/// Lays the files of a region around the origin. Gives its size, and the place
/// it was at.
fn arrange_region(
    places: &mut [Place],
    members: &[usize],
    links: &[(usize, usize)],
    pull: &impl Fn(usize, usize) -> f64,
    at: &mut Option<(f64, f64)>,
) -> Circle {
    if members.is_empty() {
        return Circle::new(REGION_EDGE);
    }
    let index_of: HashMap<usize, usize> =
        members.iter().enumerate().map(|(here, place)| (*place, here)).collect();
    let springs: Vec<_> = links
        .iter()
        .filter_map(|(a, b)| {
            Some(Spring { a: *index_of.get(a)?, b: *index_of.get(b)?, weight: pull(*a, *b) })
        })
        .collect();

    let before: Vec<_> = members.iter().filter_map(|place| places[*place].at).collect();
    let middle = (!before.is_empty()).then(|| {
        let count = before.len() as f64;
        (
            before.iter().map(|(x, ..)| x).sum::<f64>() / count,
            before.iter().map(|(_, y, _)| y).sum::<f64>() / count,
        )
    });
    if at.is_none() {
        *at = middle;
    }
    let stayed = before.iter().filter(|(.., stayed)| *stayed).count() * 2 > members.len();
    let mut bodies: Vec<_> = members.iter().map(|place| Circle::new(places[*place].place.r)).collect();
    match (*at, middle) {
        (Some(around), Some(_)) => {
            for (body, place) in bodies.iter_mut().zip(members) {
                // New files come in from the edge.
                let (x, y) = places[*place].at.map_or_else(
                    || {
                        let angle = *place as f64 * GOLDEN_ANGLE;
                        (angle.cos() * 260.0, angle.sin() * 260.0)
                    },
                    |(x, y, _)| (x - around.0, y - around.1),
                );
                // Files from all over the map have to come together first.
                let nearer = if stayed { 1.0 } else { 0.35 };
                (body.x, body.y) = (x * nearer, y * nearer);
            }
        }
        _ => spiral(&mut bodies, FILE_GAP),
    }
    settle(&mut bodies, &springs, FILE_GAP, if stayed { 0.12 } else { 1.0 }, 1.0);
    let around = enclose(&bodies);
    for (body, place) in bodies.iter().zip(members) {
        let place = &mut places[*place].place;
        (place.x, place.y) = (body.x - around.x, body.y - around.y);
    }
    if stayed && let Some(at) = at {
        // The middle moved with the files, and not the files with the middle.
        at.0 += around.x;
        at.1 += around.y;
    }
    Circle::new(around.r + REGION_EDGE)
}

fn arrange_regions(regions: &mut [Region], between: &HashMap<(usize, usize), f64>) {
    let mut springs: Vec<_> =
        between.iter().map(|((a, b), weight)| Spring { a: *a, b: *b, weight: weight.ln_1p() }).collect();
    // A map has no order, but the same project has to give the same picture.
    springs.sort_by_key(|spring| (spring.a, spring.b));
    let mut bodies: Vec<_> = regions.iter().map(|region| Circle::new(region.place.r)).collect();
    let placed = regions.iter().filter(|region| region.at.is_some()).count();
    if placed * 2 > regions.len() {
        for (index, (body, region)) in bodies.iter_mut().zip(regions.iter()).enumerate() {
            let angle = index as f64 * GOLDEN_ANGLE;
            (body.x, body.y) = region.at.unwrap_or((angle.cos() * 900.0, angle.sin() * 900.0));
        }
        settle(&mut bodies, &springs, REGION_GAP, 0.05, 1.7);
    } else {
        spiral(&mut bodies, REGION_GAP);
        settle(&mut bodies, &springs, REGION_GAP, 1.0, 1.7);
    }
    for (region, body) in regions.iter_mut().zip(&bodies) {
        region.place = *body;
    }
}

const GOLDEN_ANGLE: f64 = 2.399_963_229_728_653;

/// The biggest in the middle and the others around it, as in a sunflower.
fn spiral(bodies: &mut [Circle], gap: f64) {
    let mut order: Vec<_> = (0..bodies.len()).collect();
    order.sort_by(|a, b| bodies[*b].r.total_cmp(&bodies[*a].r).then(a.cmp(b)));
    let mut area = 0.0;
    for (rank, index) in order.into_iter().enumerate() {
        let angle = rank as f64 * GOLDEN_ANGLE;
        let distance = if rank == 0 { 0.0 } else { f64::sqrt(area) * 1.1 };
        (bodies[index].x, bodies[index].y) = (angle.cos() * distance, angle.sin() * distance);
        area += (bodies[index].r + gap / 2.0).powi(2);
    }
}

/// Pulls linked bodies together and everything to the middle, and pushes apart
/// what overlaps. `heat` says how far things may move. Screens are wide, so
/// `flatten` pulls harder from above and below.
fn settle(bodies: &mut [Circle], springs: &[Spring], gap: f64, heat: f64, flatten: f64) {
    const STEPS: u32 = 320;
    if bodies.len() < 2 {
        if let Some(body) = bodies.first_mut().filter(|_| heat > 0.5) {
            (body.x, body.y) = (0.0, 0.0);
        }
        return;
    }
    for step in 0..STEPS {
        let cool = heat * (1.0 - f64::from(step) / f64::from(STEPS));
        for spring in springs {
            let (a, b) = (bodies[spring.a], bodies[spring.b]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let distance = dx.hypot(dy).max(1e-6);
            let slack = distance - (a.r + b.r + gap);
            if slack > 0.0 {
                let force = (slack * 0.09 * spring.weight * cool).min(slack * 0.4) / distance;
                // The heavier one moves less.
                let share = b.r.powi(2) / (a.r.powi(2) + b.r.powi(2));
                bodies[spring.a].x += dx * force * share;
                bodies[spring.a].y += dy * force * share;
                bodies[spring.b].x -= dx * force * (1.0 - share);
                bodies[spring.b].y -= dy * force * (1.0 - share);
            }
        }
        for body in bodies.iter_mut() {
            body.x -= body.x * 0.018 * cool;
            body.y -= body.y * 0.018 * cool * flatten;
        }
        push_apart(bodies, gap);
    }
    // Until nothing overlaps any more.
    for _ in 0..400 {
        if !push_apart(bodies, gap) {
            break;
        }
    }
}

/// Whether anything had to move.
fn push_apart(bodies: &mut [Circle], gap: f64) -> bool {
    let largest = bodies.iter().map(|body| body.r).fold(0.0, f64::max);
    let cell = 2.0 * largest + gap;
    let cell_of = |body: &Circle| ((body.x / cell).floor() as i64, (body.y / cell).floor() as i64);
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (index, body) in bodies.iter().enumerate() {
        grid.entry(cell_of(body)).or_default().push(index);
    }
    let mut moved = false;
    for index in 0..bodies.len() {
        let (column, row) = cell_of(&bodies[index]);
        for other in (-1..=1)
            .flat_map(|dx| (-1..=1).map(move |dy| (column + dx, row + dy)))
            .filter_map(|cell| grid.get(&cell))
            .flatten()
            .copied()
        {
            if other <= index {
                continue;
            }
            let (a, b) = (bodies[index], bodies[other]);
            let (mut dx, mut dy) = (b.x - a.x, b.y - a.y);
            let wanted = a.r + b.r + gap;
            let mut distance = dx.hypot(dy);
            if distance >= wanted - 0.01 {
                continue;
            }
            if distance < 1e-6 {
                // In the same spot; any direction will do, but always the same.
                let angle = other as f64 * GOLDEN_ANGLE;
                (dx, dy, distance) = (angle.cos(), angle.sin(), 1.0);
            }
            let push = (wanted - distance.min(wanted)) / distance;
            let share = b.r.powi(2) / (a.r.powi(2) + b.r.powi(2));
            bodies[index].x -= dx * push * share;
            bodies[index].y -= dy * push * share;
            bodies[other].x += dx * push * (1.0 - share);
            bodies[other].y += dy * push * (1.0 - share);
            moved = true;
        }
    }
    moved
}

/// Turns each new region so that its files face what they are linked to.
fn turn_regions(
    regions: &[Region],
    places: &mut [Place],
    members: &[Vec<usize>],
    links: &[(usize, usize)],
    known: &[bool],
) {
    const TURNS: u32 = 24;
    let mut outward: Vec<Vec<(usize, usize)>> = vec![Vec::new(); regions.len()];
    for (a, b) in links {
        if places[*a].region != places[*b].region {
            outward[places[*a].region].push((*a, *b));
            outward[places[*b].region].push((*b, *a));
        }
    }
    for _ in 0..2 {
        for index in 0..regions.len() {
            if known[index] || members[index].len() < 2 {
                continue;
            }
            let here = regions[index].place;
            let length = |cos: f64, sin: f64, mirror: f64| {
                outward[index]
                    .iter()
                    .map(|(own, other)| {
                        let own = places[*own].place;
                        let (x, y) = (own.x * mirror, own.y);
                        let far = places[*other].place;
                        let there = regions[places[*other].region].place;
                        (here.x + x * cos - y * sin - there.x - far.x)
                            .hypot(here.y + x * sin + y * cos - there.y - far.y)
                    })
                    .sum::<f64>()
            };
            let (cos, sin, mirror) = (0..TURNS)
                .flat_map(|turn| {
                    let angle = std::f64::consts::TAU * f64::from(turn) / f64::from(TURNS);
                    [(angle.cos(), angle.sin(), 1.0), (angle.cos(), angle.sin(), -1.0)]
                })
                .min_by(|a, b| length(a.0, a.1, a.2).total_cmp(&length(b.0, b.1, b.2)))
                .unwrap_or((1.0, 0.0, 1.0));
            for member in &members[index] {
                let place = &mut places[*member].place;
                let (x, y) = (place.x * mirror, place.y);
                (place.x, place.y) = (x * cos - y * sin, x * sin + y * cos);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: usize) -> (Vec<Region>, Vec<Place>, Vec<(usize, usize)>) {
        let regions = (0..5).map(|_| Region::default()).collect();
        let places = (0..files)
            .map(|index| Place {
                region: index % 5,
                lines: 40 + (index as u32 * 37) % 600,
                names: (0..index % 9)
                    .map(|name| Name {
                        lines: 12,
                        parent: (name > 0 && index % 2 == 0).then_some(0),
                        ..Name::default()
                    })
                    .collect(),
                ..Place::default()
            })
            .collect();
        // The links of a file stay the same when there are more files.
        let links = (5..files).flat_map(|a| [(a, a - 5), (a, a * 7 % a.min(110))]);
        (regions, places, links.collect())
    }

    fn overlap(places: &[Place]) -> f64 {
        let mut worst: f64 = 0.0;
        for (index, a) in places.iter().enumerate() {
            for b in &places[..index] {
                let distance = (a.place.x - b.place.x).hypot(a.place.y - b.place.y);
                worst = worst.max(a.place.r + b.place.r - distance);
            }
        }
        worst
    }

    #[test]
    fn nothing_overlaps_and_the_result_is_always_the_same() {
        let (mut regions, mut places, links) = project(180);
        arrange(&mut regions, &mut places, &links);
        assert!(overlap(&places) < 0.5, "overlap of {}", overlap(&places));
        for place in &places {
            let region = regions[place.region].place;
            let distance = (place.place.x - region.x).hypot(place.place.y - region.y);
            assert!(distance + place.place.r <= region.r + 0.5);
            for name in &place.names {
                assert!(name.place.x.hypot(name.place.y) + name.place.r <= place.place.r + 0.01);
            }
        }
        let (mut again, mut others, links) = project(180);
        arrange(&mut again, &mut others, &links);
        assert!(places.iter().zip(&others).all(|(a, b)| a.place == b.place));
    }

    #[test]
    fn a_new_file_hardly_moves_the_others() {
        let (mut regions, mut places, links) = project(120);
        arrange(&mut regions, &mut places, &links);
        let (mut later, mut grown, more) = project(121);
        for (new, old) in later.iter_mut().zip(&regions) {
            new.at = Some((old.place.x, old.place.y));
        }
        for (new, old) in grown.iter_mut().zip(&places) {
            new.at = Some((old.place.x, old.place.y, true));
        }
        arrange(&mut later, &mut grown, &more);
        assert!(overlap(&grown) < 0.5);
        let mut moved: Vec<_> = grown
            .iter()
            .zip(&places)
            .map(|(new, old)| (new.place.x - old.place.x).hypot(new.place.y - old.place.y))
            .collect();
        moved.sort_by(f64::total_cmp);
        // Half of a small file, on a map that is thousands wide.
        assert!(moved[moved.len() / 2] < 12.0, "half of them moved {}", moved[moved.len() / 2]);
        assert!(moved[moved.len() * 9 / 10] < 45.0, "a tenth moved {}", moved[moved.len() * 9 / 10]);
    }

    #[test]
    fn a_large_project_is_laid_out_in_reasonable_time() {
        let started = std::time::Instant::now();
        let (mut regions, mut places, links) = project(1200);
        arrange(&mut regions, &mut places, &links);
        assert!(overlap(&places) < 0.5);
        assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
    }
}
