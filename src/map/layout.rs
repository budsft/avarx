//! Decides where everything lies on a map. The same project always gives the
//! same map, and a changed one starts from where things were, so that people
//! find them again.

use std::collections::HashMap;

use super::pack::{Circle, enclose, pack};

/// Room between two files of a region, and between files of different ones.
const FILE_GAP: f64 = 15.0;
const REGION_GAP: f64 = 62.0;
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
    let mut springs: Vec<_> =
        between.iter().map(|((a, b), weight)| Spring { a: *a, b: *b, weight: weight.ln_1p() }).collect();
    // A map has no order, but the same project has to give the same picture.
    springs.sort_by_key(|spring| (spring.a, spring.b));
    arrange_regions(regions, &springs);

    // Everything was laid out around the middle of its region until now.
    let known: Vec<_> =
        members.iter().map(|members| members.iter().any(|index| places[*index].at.is_some())).collect();
    turn_regions(regions, places, &members, links, &known);
    let stayed = places.iter().filter(|place| matches!(place.at, Some((.., true)))).count();
    join_regions(regions, places, &members, &springs, heat(stayed, places.len()));
    for (region, members) in regions.iter().zip(&members) {
        for member in members {
            places[*member].place.x += region.place.x;
            places[*member].place.y += region.place.y;
        }
    }
    hold_still(regions, places);
}

/// Takes back what the map as a whole has moved, which is nobody's intention.
fn hold_still(regions: &mut [Region], places: &mut [Place]) {
    let mut sum = (0.0, 0.0, 0.0);
    for place in places.iter() {
        if let Some((x, y, true)) = place.at {
            sum = (sum.0 + place.place.x - x, sum.1 + place.place.y - y, sum.2 + 1.0);
        }
    }
    if sum.2 == 0.0 {
        return;
    }
    let (dx, dy) = (sum.0 / sum.2, sum.1 / sum.2);
    let circles = regions
        .iter_mut()
        .map(|region| &mut region.place)
        .chain(places.iter_mut().map(|place| &mut place.place));
    for circle in circles {
        circle.x -= dx;
        circle.y -= dy;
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
    let stayed = before.iter().filter(|(.., stayed)| *stayed).count();
    let mut bodies: Vec<_> = members.iter().map(|place| Circle::new(places[*place].place.r)).collect();
    if before.is_empty() {
        spiral(&mut bodies, FILE_GAP);
    } else {
        let count = before.len() as f64;
        let around = at.unwrap_or_else(|| {
            let sum = before.iter().fold((0.0, 0.0), |sum, (x, y, _)| (sum.0 + x, sum.1 + y));
            (sum.0 / count, sum.1 / count)
        });
        *at = Some(around);
        gather(&mut bodies, members, places, around);
    }
    settle(&mut bodies, &springs, FILE_GAP, heat(stayed, members.len()), 1.0);
    let around = enclose(&bodies);
    for (body, place) in bodies.iter().zip(members) {
        let place = &mut places[*place].place;
        (place.x, place.y) = (body.x - around.x, body.y - around.y);
    }
    if stayed > 0
        && let Some(at) = at
    {
        // The middle moved with the files, and not the files with the middle.
        at.0 += around.x;
        at.1 += around.y;
    }
    Circle::new(around.r + REGION_EDGE)
}

/// How far things may move: freely on a new map, and hardly at all when most of
/// it is as it was.
fn heat(stayed: usize, all: usize) -> f64 {
    let new = 1.0 - stayed as f64 / all.max(1) as f64;
    (new * 2.5).clamp(0.01, 1.0)
}

/// Files that were in this region stay where they were. The others come to its
/// edge from the side where they were, however far that is.
fn gather(bodies: &mut [Circle], members: &[usize], places: &[Place], around: (f64, f64)) {
    let mut area = 0.0;
    let mut coming = Vec::new();
    for (index, (body, place)) in bodies.iter_mut().zip(members).enumerate() {
        match places[*place].at {
            Some((x, y, true)) => {
                (body.x, body.y) = (x - around.0, y - around.1);
                area += (body.r + FILE_GAP / 2.0).powi(2);
            }
            Some((x, y, false)) => {
                let (dx, dy) = (x - around.0, y - around.1);
                coming.push((dx.hypot(dy), dy.atan2(dx), index));
            }
            None => coming.push((f64::MAX, index as f64 * GOLDEN_ANGLE, index)),
        }
    }
    coming.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
    for (_, angle, index) in coming {
        let distance = f64::sqrt(area) * 1.15 + bodies[index].r;
        (bodies[index].x, bodies[index].y) = (angle.cos() * distance, angle.sin() * distance);
        area += (bodies[index].r + FILE_GAP / 2.0).powi(2);
    }
}

/// Gives every region a first place. Those that had one keep it.
fn arrange_regions(regions: &mut [Region], springs: &[Spring]) {
    let placed = regions.iter().filter(|region| region.at.is_some()).count();
    if placed * 2 > regions.len() {
        for (index, region) in regions.iter_mut().enumerate() {
            let angle = index as f64 * GOLDEN_ANGLE;
            (region.place.x, region.place.y) =
                region.at.unwrap_or((angle.cos() * 900.0, angle.sin() * 900.0));
        }
        return;
    }
    let mut bodies: Vec<_> = regions.iter().map(|region| Circle::new(region.place.r)).collect();
    spiral(&mut bodies, 0.0);
    settle(&mut bodies, springs, 0.0, 1.0, 2.6);
    for (region, body) in regions.iter_mut().zip(&bodies) {
        region.place = *body;
    }
}

/// Moves regions together until their files are as close as they may be. They
/// touch by their real shape, as countries do, and not by a circle around it.
fn join_regions(
    regions: &mut [Region],
    places: &[Place],
    members: &[Vec<usize>],
    springs: &[Spring],
    heat: f64,
) {
    const STEPS: u32 = 220;
    let shapes: Vec<Vec<Circle>> = members
        .iter()
        .map(|members| members.iter().map(|index| places[*index].place).collect())
        .collect();
    let weight: Vec<f64> = shapes
        .iter()
        .map(|shape| shape.iter().map(|file| file.r.powi(2)).sum::<f64>().max(1.0))
        .collect();
    let all: f64 = weight.iter().sum();
    for step in 0..STEPS {
        let cool = heat * (1.0 - f64::from(step) / f64::from(STEPS));
        let middle = regions.iter().zip(&weight).fold((0.0, 0.0), |sum, (region, weight)| {
            (sum.0 + region.place.x * weight / all, sum.1 + region.place.y * weight / all)
        });
        for region in regions.iter_mut() {
            region.place.x -= (region.place.x - middle.0) * 0.009 * cool;
            region.place.y -= (region.place.y - middle.1) * 0.034 * cool;
        }
        for spring in springs {
            let (a, b) = (regions[spring.a].place, regions[spring.b].place);
            let pull = 0.004 * spring.weight.min(3.0) * cool;
            let share = weight[spring.b] / (weight[spring.a] + weight[spring.b]);
            let (dx, dy) = ((b.x - a.x) * pull, (b.y - a.y) * pull);
            regions[spring.a].place.x += dx * share;
            regions[spring.a].place.y += dy * share;
            regions[spring.b].place.x -= dx * (1.0 - share);
            regions[spring.b].place.y -= dy * (1.0 - share);
        }
        keep_apart(regions, &shapes, &weight);
    }
    for _ in 0..200 {
        if !keep_apart(regions, &shapes, &weight) {
            break;
        }
    }
}

/// Pushes regions apart where files of both are too close. Whether any were.
fn keep_apart(regions: &mut [Region], shapes: &[Vec<Circle>], weight: &[f64]) -> bool {
    let mut moved = false;
    for a in 0..regions.len() {
        for b in a + 1..regions.len() {
            let (from, to) = (regions[a].place, regions[b].place);
            let reach = from.r + to.r + REGION_GAP - 2.0 * REGION_EDGE;
            if (to.x - from.x).hypot(to.y - from.y) >= reach {
                continue;
            }
            // The two files that are closest say in which direction to go.
            let mut worst = (0.05, 0.0, 0.0);
            for one in &shapes[a] {
                let (x, y) = (from.x + one.x, from.y + one.y);
                if (to.x - x).hypot(to.y - y) >= one.r + to.r + REGION_GAP {
                    continue;
                }
                for other in &shapes[b] {
                    let (dx, dy) = (to.x + other.x - x, to.y + other.y - y);
                    let distance = dx.hypot(dy);
                    let overlap = one.r + other.r + REGION_GAP - distance;
                    if overlap > worst.0 {
                        worst = if distance > 1e-6 {
                            (overlap, dx / distance, dy / distance)
                        } else {
                            (overlap, 1.0, 0.0)
                        };
                    }
                }
            }
            let (overlap, dx, dy) = worst;
            if overlap <= 0.05 {
                continue;
            }
            // Deep inside of each other, the way out is away from the middle.
            let (mx, my) = (to.x - from.x, to.y - from.y);
            let far = mx.hypot(my);
            let (dx, dy) =
                if overlap > REGION_GAP && far > 1e-6 { (mx / far, my / far) } else { (dx, dy) };
            let share = weight[b] / (weight[a] + weight[b]);
            let step = overlap * 0.7;
            regions[a].place.x -= dx * step * share;
            regions[a].place.y -= dy * step * share;
            regions[b].place.x += dx * step * (1.0 - share);
            regions[b].place.y += dy * step * (1.0 - share);
            moved = true;
        }
    }
    moved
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
        println!("moved {:.1} and {:.1}", moved[moved.len() / 2], moved[moved.len() * 9 / 10]);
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
