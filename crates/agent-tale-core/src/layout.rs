//! Where each linked tale sits on the graph's disc, worked out when the site is built.
//!
//! The tales come most linked first. The layout pulls linked tales together, pushes every pair
//! apart, and draws each tale towards a ring for its place in that order, so the most linked
//! sit near the middle; then it spreads any two that are still too close, centres the whole on
//! its middle point and scales it out until the farthest tale reaches the radius.
//!
//! The same tales and links always give the same numbers, on any machine. The work uses only
//! addition, subtraction, multiplication, division and square roots, which IEEE 754 defines
//! exactly; never the platform's `sin`, `cos` or `atan2`. It takes a fixed number of steps, and
//! uses no randomness and no clock.

use std::f64::consts::PI;

/// The farthest a tale's centre sits from the middle, the disc being 1. The rest of the disc is
/// the margin, where the labels go.
pub const RADIUS: f64 = 0.75;

/// Steps of the pull and push.
const STEPS: usize = 300;
/// The most rounds of spreading tales that are too close.
const SPREAD_ROUNDS: usize = 300;
/// The golden angle's cosine and sine, written out so no machine's own trigonometry is used.
const GOLDEN: (f64, f64) = (-0.737_368_878_078_319_7, 0.675_490_294_261_523_8);

/// A tale's place on the disc: the middle is (0, 0), `y` points down, the edge is 1 away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    /// How far from the middle.
    pub fn radius(self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    /// The distance to another point.
    pub fn distance(self, other: Self) -> f64 {
        let (dx, dy) = (self.x - other.x, self.y - other.y);
        (dx * dx + dy * dy).sqrt()
    }

    /// Its own angle round the middle, in whole degrees from 0 to 359, clockwise from the right
    /// (as `y` points down). The middle itself is 0.
    pub fn angle(self) -> u32 {
        let degrees = atan2(self.y, self.x) * 180.0 / PI;
        let whole = degrees.round().rem_euclid(360.0);
        // `whole` is a whole number from 0 to 360; 360 is 0.
        (0..360).find(|d| f64::from(*d) == whole).unwrap_or(0)
    }
}

/// The least distance between two tales, for `count` of them. It shrinks as the disc fills.
pub fn min_gap(count: usize) -> f64 {
    let n = count.max(1) as f64;
    (1.2 * RADIUS / n.sqrt()).min(0.34)
}

/// Lay out `count` tales, most linked first, joined by `links` (index pairs, each once). Each
/// coordinate is rounded to four places.
pub fn lay_out(count: usize, links: &[(usize, usize)]) -> Vec<Point> {
    let n = count;
    if n == 0 {
        return Vec::new();
    }
    let ring = |i: usize| -> f64 {
        if n < 2 {
            0.0
        } else {
            RADIUS * 0.9 * (i as f64 / (n - 1) as f64).sqrt()
        }
    };

    // Start on a sunflower spiral: each tale on its own ring, turned by the golden angle.
    let mut p: Vec<Point> = Vec::with_capacity(n);
    let mut dir = (0.0_f64, -1.0_f64);
    for i in 0..n {
        let r = ring(i);
        p.push(Point {
            x: r * dir.0,
            y: r * dir.1,
        });
        dir = (
            dir.0 * GOLDEN.0 - dir.1 * GOLDEN.1,
            dir.0 * GOLDEN.1 + dir.1 * GOLDEN.0,
        );
    }

    let k = 0.9 * (PI * RADIUS * RADIUS / n as f64).sqrt();
    for step in 0..STEPS {
        let mut push = vec![(0.0_f64, 0.0_f64); n];
        // Every pair pushes apart.
        for i in 0..n {
            for j in i + 1..n {
                let (dx, dy) = (p[i].x - p[j].x, p[i].y - p[j].y);
                let d2 = (dx * dx + dy * dy).max(1e-9);
                let f = k * k / d2;
                push[i].0 += dx * f;
                push[i].1 += dy * f;
                push[j].0 -= dx * f;
                push[j].1 -= dy * f;
            }
        }
        // Linked tales pull together.
        for &(i, j) in links.iter().filter(|(i, j)| i != j && *i < n && *j < n) {
            let (dx, dy) = (p[i].x - p[j].x, p[i].y - p[j].y);
            let d = (dx * dx + dy * dy).max(1e-9).sqrt();
            let f = d / k;
            push[i].0 -= dx * f;
            push[i].1 -= dy * f;
            push[j].0 += dx * f;
            push[j].1 += dy * f;
        }
        // Each tale is drawn towards its ring.
        for (i, q) in p.iter().enumerate() {
            let r = q.radius();
            if r > 1e-9 {
                let f = 8.0 * (ring(i) - r) / r * k / RADIUS;
                push[i].0 += q.x * f;
                push[i].1 += q.y * f;
            }
        }
        // A step no longer than the temperature, which cools to almost nothing.
        let most = 0.08 * (1.0 - step as f64 / STEPS as f64) + 0.002;
        for (q, d) in p.iter_mut().zip(&push) {
            let len = (d.0 * d.0 + d.1 * d.1).sqrt();
            if len > 1e-12 {
                let m = len.min(most) / len;
                q.x += d.0 * m;
                q.y += d.1 * m;
            }
            keep_inside(q, RADIUS);
        }
    }

    // Centre the tales on their middle point.
    let (sx, sy) = p.iter().fold((0.0, 0.0), |(a, b), q| (a + q.x, b + q.y));
    let (cx, cy) = (sx / n as f64, sy / n as f64);
    for q in &mut p {
        q.x -= cx;
        q.y -= cy;
        keep_inside(q, RADIUS);
    }

    // Spread any two still closer than the gap, and a little more: rounding each coordinate to
    // four places can bring two tales up to 0.00015 closer.
    let gap = min_gap(n) + 2e-4;
    for _ in 0..SPREAD_ROUNDS {
        let mut moved = false;
        for i in 0..n {
            for j in i + 1..n {
                let (dx, dy) = (p[i].x - p[j].x, p[i].y - p[j].y);
                let d2 = dx * dx + dy * dy;
                if d2 < gap * gap {
                    let d = d2.sqrt();
                    let (ux, uy) = if d < 1e-12 {
                        (1.0, 0.0)
                    } else {
                        (dx / d, dy / d)
                    };
                    let half = (gap - d) / 2.0;
                    p[i].x += ux * half;
                    p[i].y += uy * half;
                    p[j].x -= ux * half;
                    p[j].y -= uy * half;
                    moved = true;
                }
            }
        }
        for q in &mut p {
            keep_inside(q, RADIUS);
        }
        if !moved {
            break;
        }
    }

    // Fill the disc: the farthest tale goes out to the radius. Scaling out keeps every gap.
    let far = p.iter().map(|q| q.radius()).fold(0.0, f64::max);
    if far > 1e-9 && far < RADIUS {
        let s = RADIUS / far;
        for q in &mut p {
            q.x *= s;
            q.y *= s;
        }
    }

    p.into_iter()
        .map(|mut q| {
            // Just inside, so rounding cannot carry it over the radius.
            keep_inside(&mut q, RADIUS - 1e-4);
            Point {
                x: round4(q.x),
                y: round4(q.y),
            }
        })
        .collect()
}

fn keep_inside(q: &mut Point, radius: f64) {
    let r = q.radius();
    if r > radius {
        q.x *= radius / r;
        q.y *= radius / r;
    }
}

fn round4(v: f64) -> f64 {
    let r = (v * 10_000.0).round() / 10_000.0;
    // No "-0" in the numbers.
    if r == 0.0 { 0.0 } else { r }
}

/// The angle of (x, y) in radians, from −π to π, with arithmetic and square roots only.
fn atan2(y: f64, x: f64) -> f64 {
    if x == 0.0 && y == 0.0 {
        return 0.0;
    }
    if y.abs() <= x.abs() {
        let a = atan(y / x);
        if x > 0.0 {
            a
        } else if y >= 0.0 {
            a + PI
        } else {
            a - PI
        }
    } else {
        let a = atan(x / y);
        if y > 0.0 { PI / 2.0 - a } else { -PI / 2.0 - a }
    }
}

/// The arctangent of `z`, for `z` from −1 to 1: halved twice (to within ±0.2), then its series.
fn atan(z: f64) -> f64 {
    let z1 = z / (1.0 + (1.0 + z * z).sqrt());
    let z2 = z1 / (1.0 + (1.0 + z1 * z1).sqrt());
    let square = z2 * z2;
    let mut term = z2;
    let mut sum = 0.0;
    for k in 0..12 {
        sum += term / f64::from(2 * k + 1);
        term *= -square;
    }
    4.0 * sum
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real journal's shape on 18 Dec 2026, most linked first: six linked tales, three
    /// with three links, two with two, one with one; seven links.
    fn live() -> Vec<(usize, usize)> {
        vec![(4, 1), (4, 0), (1, 0), (1, 3), (0, 2), (2, 3), (2, 5)]
    }

    /// A made-up graph of `n` tales: a tree, then a link for every other tale, from a fixed
    /// sequence of numbers; ranked most linked first.
    pub(crate) fn made_up(n: usize) -> Vec<(usize, usize)> {
        let mut seed: u64 = 7;
        let mut next = |bound: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            ((seed >> 33) % bound as u64) as usize
        };
        let mut links: Vec<(usize, usize)> = (1..n).map(|i| (next(i), i)).collect();
        for _ in 0..n / 2 {
            let (a, b) = (next(n), next(n));
            if a != b && !links.contains(&(a.min(b), a.max(b))) {
                links.push((a.min(b), a.max(b)));
            }
        }
        rank(n, &links)
    }

    fn rank(n: usize, links: &[(usize, usize)]) -> Vec<(usize, usize)> {
        let mut degree = vec![0; n];
        for &(a, b) in links {
            degree[a] += 1;
            degree[b] += 1;
        }
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|&i| (std::cmp::Reverse(degree[i]), i));
        let mut place = vec![0; n];
        for (k, &i) in order.iter().enumerate() {
            place[i] = k;
        }
        links.iter().map(|&(a, b)| (place[a], place[b])).collect()
    }

    /// The four conditions the layout must meet.
    fn meets_its_conditions(n: usize, links: &[(usize, usize)]) {
        let p = lay_out(n, links);
        assert_eq!(p.len(), n);
        // 1. Inside the disc, with the margin.
        for q in &p {
            assert!(q.radius() <= RADIUS, "{q:?} is outside {RADIUS}");
        }
        // 2. No two closer than the gap.
        let gap = min_gap(n);
        for i in 0..n {
            for j in i + 1..n {
                assert!(
                    p[i].distance(p[j]) >= gap,
                    "{i} and {j} are {} apart, under {gap}",
                    p[i].distance(p[j])
                );
            }
        }
        // 3. The most linked nearer the middle than the least linked.
        assert!(
            p[0].radius() < p[n - 1].radius(),
            "{:?} {:?}",
            p[0],
            p[n - 1]
        );
        // 4. Linked tales nearer each other than unlinked ones, on average.
        let linked = |i: usize, j: usize| links.contains(&(i, j)) || links.contains(&(j, i));
        let (mut near, mut nears, mut far, mut fars) = (0.0, 0, 0.0, 0);
        for i in 0..n {
            for j in i + 1..n {
                if linked(i, j) {
                    near += p[i].distance(p[j]);
                    nears += 1;
                } else {
                    far += p[i].distance(p[j]);
                    fars += 1;
                }
            }
        }
        assert!(near / f64::from(nears) < far / f64::from(fars));
    }

    #[test]
    fn the_live_tales_meet_the_four_conditions() {
        meets_its_conditions(6, &live());
    }

    #[test]
    fn forty_made_up_tales_meet_the_four_conditions() {
        meets_its_conditions(40, &made_up(40));
    }

    #[test]
    fn two_hundred_made_up_tales_meet_the_four_conditions() {
        meets_its_conditions(200, &made_up(200));
    }

    #[test]
    fn the_same_tales_give_the_same_numbers() {
        let a = format!("{:?}", lay_out(40, &made_up(40)));
        let b = format!("{:?}", lay_out(40, &made_up(40)));
        assert_eq!(a, b);
    }

    /// The numbers written out: CI runs on another machine and another processor, so this is
    /// where "on any machine" is checked.
    #[test]
    fn the_live_layout_is_these_numbers_on_any_machine() {
        let p: Vec<(f64, f64, u32)> = lay_out(6, &live())
            .into_iter()
            .map(|q| (q.x, q.y, q.angle()))
            .collect();
        assert_eq!(format!("{p:?}"), LIVE);
    }

    const LIVE: &str = "[(-0.1006, 0.1352, 127), (0.2815, 0.3051, 47), (-0.052, -0.4193, 263), (0.4806, -0.2255, 335), (-0.0525, 0.7067, 94), (-0.557, -0.5021, 222)]";

    #[test]
    fn none_one_and_two_tales() {
        assert!(lay_out(0, &[]).is_empty());
        assert_eq!(lay_out(1, &[]), [Point { x: 0.0, y: 0.0 }]);
        let two = lay_out(2, &[(0, 1)]);
        assert!(two[0].distance(two[1]) >= min_gap(2));
    }

    #[test]
    fn the_angle_is_the_direction_from_the_middle() {
        let at = |x, y| Point { x, y }.angle();
        assert_eq!(at(1.0, 0.0), 0);
        assert_eq!(at(0.0, 1.0), 90);
        assert_eq!(at(-1.0, 0.0), 180);
        assert_eq!(at(0.0, -1.0), 270);
        assert_eq!(at(-0.1312, -0.0612), 205);
        assert_eq!(at(-0.5808, 0.3088), 152);
        assert_eq!(at(0.0, 0.0), 0);
        assert_eq!(at(1.0, -0.0001), 0);
    }

    #[test]
    fn the_series_arctangent_matches_the_real_one() {
        for i in -100..=100 {
            let z = f64::from(i) / 100.0;
            assert!((atan(z) - z.atan()).abs() < 1e-12, "{z}");
        }
    }
}
