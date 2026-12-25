//! Puts circles close together without overlap, which is how the names of a
//! file lie inside of it.

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Circle {
    pub x: f64,
    pub y: f64,
    pub r: f64,
}

impl Circle {
    pub fn new(r: f64) -> Self {
        Self { x: 0.0, y: 0.0, r }
    }

    fn overlaps(&self, other: &Self) -> bool {
        let reach = self.r + other.r - 1e-6;
        let (dx, dy) = (other.x - self.x, other.y - self.y);
        reach > 0.0 && reach * reach > dx * dx + dy * dy
    }
}

/// Moves `c` so that it touches both `a` and `b`.
fn place(b: Circle, a: Circle, c: &mut Circle) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let d2 = dx * dx + dy * dy;
    if d2 == 0.0 {
        (c.x, c.y) = (a.x + c.r, a.y);
        return;
    }
    let a2 = (a.r + c.r).powi(2);
    let b2 = (b.r + c.r).powi(2);
    if a2 > b2 {
        let x = (d2 + b2 - a2) / (2.0 * d2);
        let y = (b2 / d2 - x * x).max(0.0).sqrt();
        (c.x, c.y) = (b.x - x * dx - y * dy, b.y - x * dy + y * dx);
    } else {
        let x = (d2 + a2 - b2) / (2.0 * d2);
        let y = (a2 / d2 - x * x).max(0.0).sqrt();
        (c.x, c.y) = (a.x + x * dx - y * dy, a.y + x * dy + y * dx);
    }
}

/// Packs the circles around the origin, in their order, and gives the radius
/// of the circle around all of them. This is the front-chain algorithm of Wang
/// et al.: a new circle goes to the part of the edge nearest to the middle.
pub fn pack(circles: &mut [Circle]) -> f64 {
    let count = circles.len();
    match count {
        0 => return 0.0,
        1 => {
            (circles[0].x, circles[0].y) = (0.0, 0.0);
            return circles[0].r;
        }
        _ => {
            (circles[0].x, circles[0].y) = (-circles[1].r, 0.0);
            (circles[1].x, circles[1].y) = (circles[0].r, 0.0);
        }
    }
    if count > 2 {
        let (a, b) = (circles[0], circles[1]);
        place(b, a, &mut circles[2]);

        // The edge as a ring of indices.
        let mut next = vec![0; count];
        let mut previous = vec![0; count];
        (next[0], next[1], next[2]) = (1, 2, 0);
        (previous[1], previous[2], previous[0]) = (0, 1, 2);
        let (mut a, mut b) = (0, 1);
        let mut index = 3;
        'next: while index < count {
            let mut circle = circles[index];
            place(circles[a], circles[b], &mut circle);
            // Look along the edge, in both directions, for what is in the way.
            let (mut j, mut k) = (next[b], previous[a]);
            let (mut sj, mut sk) = (circles[b].r, circles[a].r);
            loop {
                if sj <= sk {
                    if circles[j].overlaps(&circle) {
                        b = j;
                        (next[a], previous[b]) = (b, a);
                        continue 'next;
                    }
                    sj += circles[j].r;
                    j = next[j];
                } else {
                    if circles[k].overlaps(&circle) {
                        a = k;
                        (next[a], previous[b]) = (b, a);
                        continue 'next;
                    }
                    sk += circles[k].r;
                    k = previous[k];
                }
                if j == next[k] {
                    break;
                }
            }
            circles[index] = circle;
            (previous[index], next[index]) = (a, b);
            (next[a], previous[b]) = (index, index);

            let score = |node: usize| {
                let (a, b) = (circles[node], circles[next[node]]);
                let both = a.r + b.r;
                ((a.x * b.r + b.x * a.r) / both).powi(2) + ((a.y * b.r + b.y * a.r) / both).powi(2)
            };
            let (mut best, mut node) = (a, next[index]);
            while node != index {
                if score(node) < score(best) {
                    best = node;
                }
                node = next[node];
            }
            a = best;
            b = next[a];
            index += 1;
        }
    }
    let around = enclose(circles);
    for circle in circles.iter_mut() {
        circle.x -= around.x;
        circle.y -= around.y;
    }
    around.r
}

/// A circle around all others, close to the smallest one.
pub fn enclose(circles: &[Circle]) -> Circle {
    let count = circles.len().max(1) as f64;
    let mut around = Circle {
        x: circles.iter().map(|circle| circle.x).sum::<f64>() / count,
        y: circles.iter().map(|circle| circle.y).sum::<f64>() / count,
        r: 0.0,
    };
    let reach = |x: f64, y: f64, circle: &Circle| (circle.x - x).hypot(circle.y - y) + circle.r;
    // Steps towards the farthest one that get smaller and smaller.
    for step in 1..=160 {
        let farthest = circles
            .iter()
            .max_by(|a, b| reach(around.x, around.y, a).total_cmp(&reach(around.x, around.y, b)));
        let Some(farthest) = farthest else { break };
        around.x += (farthest.x - around.x) / f64::from(step + 1);
        around.y += (farthest.y - around.y) / f64::from(step + 1);
    }
    around.r = circles.iter().map(|circle| reach(around.x, around.y, circle)).fold(0.0, f64::max);
    around
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_circles_do_not_overlap_and_lie_close() {
        for count in [1, 2, 3, 4, 9, 60, 300] {
            let mut circles: Vec<_> =
                (0..count).map(|index| Circle::new(2.0 + f64::from(index * 7 % 5))).collect();
            let radius = pack(&mut circles);
            for (index, a) in circles.iter().enumerate() {
                assert!(a.x.hypot(a.y) + a.r <= radius + 1e-6, "{count}: outside");
                for b in &circles[..index] {
                    let distance = (a.x - b.x).hypot(a.y - b.y);
                    assert!(distance > a.r + b.r - 1e-3, "{count}: {a:?} is in {b:?}");
                }
            }
            let filled: f64 = circles.iter().map(|circle| circle.r.powi(2)).sum();
            assert!(
                count < 60 || filled / radius.powi(2) > 0.6,
                "{count}: only {}",
                filled / radius.powi(2)
            );
        }
    }
}
