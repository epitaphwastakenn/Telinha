//! SealScreen patch: fewer draw batches.
//!
//! Primitives get their `order` from how they stack (`BoundsTree`), and are drawn in
//! batches of one kind, a batch ending wherever the next primitive in that order is of
//! another kind. Separate parts of the window still interleave by order, so a frame with
//! many separate drawings at different depths makes many small batches. Here only
//! primitives whose drawn pixels meet keep their order; the others are regrouped into
//! levels, each drawn kind by kind, so that most frames take a few batches of each kind.
//! What every pixel receives, and in which order, does not change.
//!
//! Paths are rasterized into an atlas before they are composited (see
//! `DirectXRenderer::rasterize_paths`): the paths of a former batch that meet blend there
//! together, as one unit, in a slot of their own; units are then composited one after the
//! other like any other primitive.

use std::ops::Range;

use super::{DrawOrder, PathUnit, PrimitiveKind, Scene};
use crate::{
    AtlasTextureId, Bounds, ContentMask, DevicePixels, ScaledPixels, TransformationMatrix, point,
    size,
};

/// Kinds drawn within a level, in the order of `PrimitiveKind`: a new order is
/// `level * KINDS + kind`.
const KINDS: u32 = 8;
/// Device pixels across a cell of the grid overlaps are found with (as a power of two)...
const CELL_SHIFT: u32 = 5;
/// ...unless the frame is so large that the grid would need more cells than this across.
const MAX_CELLS: i64 = 128;
/// Marks an entry of `Leveler::merged` that is a unit, not another path.
const UNIT: u32 = 1 << 31;

/// Below these alphas, a shadow (as `shadow_fragment` computes it) adds less than half an
/// 8-bit step anywhere `i / 8` blur radii or more outside its bounds. `SHADOW_ALPHA_LIMITS`
/// in shaders.hlsl must match.
const SHADOW_ALPHA_LIMITS: [f32; 24] = [
    0.003849, 0.004273, 0.004796, 0.005442, 0.006242, 0.007239, 0.00849, 0.01007, 0.0121,
    0.01472, 0.01816, 0.02269, 0.02876, 0.03696, 0.04813, 0.06352, 0.08488, 0.1147, 0.1568,
    0.2165, 0.3015, 0.423, 0.5973, 0.8477,
];

/// How far around its bounds a shadow may draw: one step further than `shadow_margin` in
/// shaders.hlsl, against rounding, and never more than three blur radii.
fn shadow_reach(blur_radius: f32, alpha: f32) -> f32 {
    let steps = SHADOW_ALPHA_LIMITS
        .iter()
        .position(|limit| alpha < *limit)
        .map_or(24, |step| step + 1);
    steps as f32 * 0.125 * blur_radius.max(0.)
}

/// What `Scene::relevel` keeps between frames, so it allocates nothing once warm.
#[derive(Default)]
pub(crate) struct Leveler {
    /// The primitives in the order they were drawn in until now.
    sequence: Vec<Item>,
    /// The pixels each primitive of `sequence` may draw on.
    areas: Vec<Area>,
    /// The new order of each primitive of `sequence`.
    orders: Vec<DrawOrder>,
    /// What else orders each primitive of `sequence` within its kind in a level (see
    /// `tag`; for paths, the rank of their unit).
    tags: Vec<u32>,
    grid: Grid,
    /// The units of the batch of paths being placed: their area, and their last path.
    live: Vec<(Area, u32)>,
    /// For the position of each path in `sequence`: the later path whose unit took its
    /// own in, or `UNIT` and its unit.
    merged: Vec<u32>,
    /// Every unit of paths of the frame, as placed.
    units: Vec<PlacedUnit>,
    /// The unit of each path, by `PathId`.
    path_units: Vec<u32>,
    /// The units in the order they are drawn in, and the rank of each in it.
    ranked: Vec<u32>,
    ranks: Vec<u32>,
    /// The positions of `sequence` in the order they are drawn in now.
    drawn: Vec<u32>,
    /// For each kind, its primitives (by index) in the order they are drawn in now.
    permutations: [Vec<u32>; KINDS as usize],
}

#[derive(Clone, Copy)]
struct Item {
    kind: PrimitiveKind,
    index: u32,
    order: DrawOrder,
    /// What came next, for primitives of one kind and order (sprites were sorted by tile).
    tie: u32,
}

struct PlacedUnit {
    order: DrawOrder,
    area: Area,
    /// The rectangle it is composited through, when its former batch held several orders
    /// (else path by path).
    around: Option<Bounds<ScaledPixels>>,
}

impl Scene {
    /// Gives every primitive a new `order`, level by level (see the module comment), sorts
    /// the primitives of each kind by it, and lists the units of paths (`path_units`).
    pub(super) fn relevel(&mut self) {
        let started = crate::platform::frame_stats::started();
        let mut leveler = std::mem::take(&mut self.leveler);
        leveler.relevel(self);
        self.leveler = leveler;
        crate::platform::frame_stats::releveled(started);
    }
}

impl Leveler {
    fn relevel(&mut self, scene: &mut Scene) {
        scene.path_units.clear();
        scene.path_composites.clear();
        self.collect(scene);
        let count = self.sequence.len();
        self.orders.clear();
        self.orders.resize(count, 0);
        self.merged.clear();
        self.merged.resize(count, 0);
        self.path_units.clear();
        self.path_units.resize(scene.paths.len(), 0);
        self.units.clear();
        let extent = self
            .areas
            .iter()
            .filter(|area| **area != Area::EVERYWHERE)
            .fold(Area::EMPTY, |extent, area| extent.union(area));
        self.grid.reset(extent);

        // No primitive goes below the last backdrop, which blurs everything drawn before it.
        let mut floor = 0;
        // One more than the highest level used so far.
        let mut top = 0;
        let mut position = 0;
        while position < count {
            let item = self.sequence[position];
            match item.kind {
                PrimitiveKind::Backdrop => {
                    let level = floor.max(top);
                    self.orders[position] = level * KINDS;
                    floor = level;
                    top = level + 1;
                    position += 1;
                }
                PrimitiveKind::Path => {
                    let end = position
                        + self.sequence[position..]
                            .iter()
                            .take_while(|item| item.kind == PrimitiveKind::Path)
                            .count();
                    self.level_paths(scene, position..end, floor, &mut top);
                    position = end;
                }
                kind => {
                    let (area, tag) = (self.areas[position], self.tags[position]);
                    let level = self.grid.level(area, kind, tag).max(floor);
                    self.grid.insert(area, kind, tag, level);
                    top = top.max(level + 1);
                    self.orders[position] = level * KINDS + kind as u32;
                    position += 1;
                }
            }
        }

        // Units of one level are composited in the order of their paths.
        self.ranked.clear();
        self.ranked.extend(0..self.units.len() as u32);
        let units = &self.units;
        self.ranked
            .sort_unstable_by_key(|unit| (units[*unit as usize].order, *unit));
        self.ranks.clear();
        self.ranks.resize(self.units.len(), 0);
        for (rank, unit) in self.ranked.iter().enumerate() {
            self.ranks[*unit as usize] = rank as u32;
        }
        for (position, item) in self.sequence.iter().enumerate() {
            if item.kind == PrimitiveKind::Path {
                self.tags[position] = self.ranks[(self.merged[position] & !UNIT) as usize];
            }
        }

        self.sort(scene);
        #[cfg(debug_assertions)]
        self.validate();
        self.list_units(scene);
    }

    /// Lists the primitives in the order `BatchIterator` drew them in until now (by order,
    /// then kind, then tile for sprites, then as they were painted), and what each covers.
    fn collect(&mut self, scene: &Scene) {
        fn items<'a, T>(
            kind: PrimitiveKind,
            primitives: &'a [T],
            order_and_tie: impl Fn(&T) -> (DrawOrder, u32) + 'a,
        ) -> impl Iterator<Item = Item> + 'a {
            primitives.iter().enumerate().map(move |(index, primitive)| {
                let (order, tie) = order_and_tie(primitive);
                Item {
                    kind,
                    index: index as u32,
                    order,
                    tie,
                }
            })
        }
        self.sequence.clear();
        self.sequence.extend(
            items(PrimitiveKind::Shadow, &scene.shadows, |p| (p.order, 0))
                .chain(items(PrimitiveKind::Quad, &scene.quads, |p| (p.order, 0)))
                .chain(items(PrimitiveKind::Path, &scene.paths, |p| (p.order, 0)))
                .chain(items(PrimitiveKind::Underline, &scene.underlines, |p| (p.order, 0)))
                .chain(items(
                    PrimitiveKind::MonochromeSprite,
                    &scene.monochrome_sprites,
                    |p| (p.order, p.tile.tile_id.0),
                ))
                .chain(items(
                    PrimitiveKind::PolychromeSprite,
                    &scene.polychrome_sprites,
                    |p| (p.order, p.tile.tile_id.0),
                ))
                .chain(items(PrimitiveKind::Surface, &scene.surfaces, |p| (p.order, 0)))
                .chain(items(PrimitiveKind::Backdrop, &scene.backdrops, |p| (p.order, 0))),
        );
        self.sequence
            .sort_unstable_by_key(|item| (item.order, item.kind, item.tie, item.index));
        self.areas.clear();
        self.areas
            .extend(self.sequence.iter().map(|item| area(scene, item)));
        self.tags.clear();
        self.tags
            .extend(self.sequence.iter().map(|item| tag(scene, item)));
    }

    /// Places a former batch of paths (`run` of the sequence) as units: paths whose areas
    /// meet (they blended together) stay together, in the rectangle around them, until it
    /// meets no other unit. Each unit goes as low as what it covers allows.
    fn level_paths(&mut self, scene: &mut Scene, run: Range<usize>, floor: u32, top: &mut u32) {
        // The batch was composited through the rectangle around all its paths when it held
        // several orders, else path by path.
        let several_orders = self.sequence[run.start].order != self.sequence[run.end - 1].order;
        let mut around: Option<Bounds<ScaledPixels>> = None;
        self.live.clear();
        for position in run.clone() {
            let path = &scene.paths[self.sequence[position].index as usize];
            let bounds = path.clipped_bounds();
            around = Some(around.map_or(bounds, |around| around.union(&bounds)));
            let mut area = self.areas[position];
            let mut ix = 0;
            while ix < self.live.len() {
                if self.live[ix].0.intersects(&area) {
                    let (other, last) = self.live.swap_remove(ix);
                    area = area.union(&other);
                    self.merged[last as usize] = position as u32;
                    // The larger area may meet units already passed.
                    ix = 0;
                } else {
                    ix += 1;
                }
            }
            self.live.push((area, position as u32));
        }
        let around = around.unwrap_or_default();

        for ix in 0..self.live.len() {
            let (area, last) = self.live[ix];
            let level = self.grid.level(area, PrimitiveKind::Path, 0).max(floor);
            self.grid.insert(area, PrimitiveKind::Path, 0, level);
            *top = (*top).max(level + 1);
            self.merged[last as usize] = UNIT | self.units.len() as u32;
            self.units.push(PlacedUnit {
                order: level * KINDS + PrimitiveKind::Path as u32,
                area,
                around: several_orders.then(|| around.intersect(&area.bounds())),
            });
        }
        // Backwards, so each path finds its unit through one that already knows it.
        for position in run.rev() {
            let next = self.merged[position];
            let unit = if next & UNIT != 0 {
                next
            } else {
                self.merged[next as usize]
            };
            self.merged[position] = unit;
            let unit = (unit & !UNIT) as usize;
            self.orders[position] = self.units[unit].order;
            let path = &mut scene.paths[self.sequence[position].index as usize];
            self.path_units[path.id.0] = unit as u32;
        }
    }

    /// Gives each primitive its new order, and sorts those of each kind by it.
    fn sort(&mut self, scene: &mut Scene) {
        self.drawn.clear();
        self.drawn.extend(0..self.sequence.len() as u32);
        let (orders, sequence, tags) = (&self.orders, &self.sequence, &self.tags);
        self.drawn.sort_unstable_by_key(|position| {
            let position = *position as usize;
            (
                orders[position],
                sequence[position].kind,
                tags[position],
                position,
            )
        });
        for permutation in &mut self.permutations {
            permutation.clear();
        }
        for position in &self.drawn {
            let item = &self.sequence[*position as usize];
            self.permutations[item.kind as usize].push(item.index);
        }
        for (position, item) in self.sequence.iter().enumerate() {
            let order = self.orders[position];
            let index = item.index as usize;
            match item.kind {
                PrimitiveKind::Shadow => scene.shadows[index].order = order,
                PrimitiveKind::Quad => scene.quads[index].order = order,
                PrimitiveKind::Path => scene.paths[index].order = order,
                PrimitiveKind::Underline => scene.underlines[index].order = order,
                PrimitiveKind::MonochromeSprite => scene.monochrome_sprites[index].order = order,
                PrimitiveKind::PolychromeSprite => scene.polychrome_sprites[index].order = order,
                PrimitiveKind::Surface => scene.surfaces[index].order = order,
                PrimitiveKind::Backdrop => scene.backdrops[index].order = order,
            }
        }
        // In the order of `PrimitiveKind`.
        let [backdrops, shadows, quads, paths, underlines, monochrome, polychrome, surfaces] =
            &mut self.permutations;
        reorder(&mut scene.backdrops, backdrops);
        reorder(&mut scene.shadows, shadows);
        reorder(&mut scene.quads, quads);
        reorder(&mut scene.paths, paths);
        reorder(&mut scene.underlines, underlines);
        reorder(&mut scene.monochrome_sprites, monochrome);
        reorder(&mut scene.polychrome_sprites, polychrome);
        reorder(&mut scene.surfaces, surfaces);
    }

    /// Lists the units of paths in the order they are composited in, each with its paths
    /// (now in that order too) and the rectangles it is composited through.
    fn list_units(&self, scene: &mut Scene) {
        let mut start = 0;
        for unit in &self.ranked {
            let placed = &self.units[*unit as usize];
            let mut end = start;
            while end < scene.paths.len() && self.path_units[scene.paths[end].id.0] == *unit {
                end += 1;
            }
            let composites = scene.path_composites.len();
            match placed.around {
                Some(around) => scene.path_composites.push(around),
                None => scene
                    .path_composites
                    .extend(scene.paths[start..end].iter().map(|path| path.clipped_bounds())),
            }
            let area = placed.area;
            scene.path_units.push(PathUnit {
                order: placed.order,
                bounds: Bounds {
                    origin: point(DevicePixels(area.left), DevicePixels(area.top)),
                    size: size(
                        DevicePixels(area.right - area.left),
                        DevicePixels(area.bottom - area.top),
                    ),
                },
                paths: start..end,
                composites: composites..scene.path_composites.len(),
            });
            start = end;
        }
    }

    /// Panics unless every two primitives whose areas meet are drawn in the order they
    /// were, and every two paths that meet blend together exactly when they did.
    #[cfg(debug_assertions)]
    fn validate(&self) {
        let mut drawn_at = vec![0; self.sequence.len()];
        for (rank, position) in self.drawn.iter().enumerate() {
            drawn_at[*position as usize] = rank;
        }
        // The first position of the former batch of each path.
        let mut batches = vec![0; self.sequence.len()];
        for position in 1..self.sequence.len() {
            if self.sequence[position].kind == PrimitiveKind::Path
                && self.sequence[position - 1].kind == PrimitiveKind::Path
            {
                batches[position] = batches[position - 1];
            } else {
                batches[position] = position;
            }
        }
        let mut by_left = (0..self.sequence.len())
            .filter(|position| !self.areas[*position].is_empty())
            .collect::<Vec<_>>();
        by_left.sort_unstable_by_key(|position| self.areas[*position].left);
        for (ix, &a) in by_left.iter().enumerate() {
            for &b in &by_left[ix + 1..] {
                if self.areas[b].left >= self.areas[a].right {
                    break;
                }
                if !self.areas[a].intersects(&self.areas[b]) {
                    continue;
                }
                let (first, second) = (a.min(b), a.max(b));
                assert!(
                    drawn_at[first] < drawn_at[second],
                    "relevel reordered overlapping primitives {:?} and {:?}",
                    self.sequence[first].kind,
                    self.sequence[second].kind,
                );
                if self.sequence[first].kind == PrimitiveKind::Path
                    && self.sequence[second].kind == PrimitiveKind::Path
                {
                    assert_eq!(
                        batches[first] == batches[second],
                        self.merged[first] == self.merged[second],
                        "relevel changed which overlapping paths blend together"
                    );
                }
            }
        }
    }
}

/// Rearranges `items` so that the `i`th is the one that was at `permutation[i]`, by swaps
/// (`permutation` is used up).
fn reorder<T>(items: &mut [T], permutation: &mut [u32]) {
    debug_assert_eq!(items.len(), permutation.len());
    const DONE: u32 = u32::MAX;
    for start in 0..permutation.len() {
        let mut current = start;
        while permutation[current] != DONE {
            let next = permutation[current] as usize;
            permutation[current] = DONE;
            if next == start {
                break;
            }
            items.swap(current, next);
            current = next;
        }
    }
}

/// What tells batches of one kind apart: the atlas texture of sprites.
fn tag(scene: &Scene, item: &Item) -> u32 {
    let index = item.index as usize;
    match item.kind {
        PrimitiveKind::MonochromeSprite => {
            texture_tag(scene.monochrome_sprites[index].tile.texture_id)
        }
        PrimitiveKind::PolychromeSprite => {
            texture_tag(scene.polychrome_sprites[index].tile.texture_id)
        }
        _ => 0,
    }
}

fn texture_tag(texture_id: AtlasTextureId) -> u32 {
    texture_id.index << 1 | texture_id.kind as u32
}

/// The pixels a primitive's shader can touch.
fn area(scene: &Scene, item: &Item) -> Area {
    fn clipped(bounds: &Bounds<ScaledPixels>, mask: &ContentMask<ScaledPixels>) -> Area {
        Area::of(&bounds.intersect(&mask.bounds))
    }
    let index = item.index as usize;
    match item.kind {
        PrimitiveKind::Shadow => {
            let shadow = &scene.shadows[index];
            let reach = shadow_reach(shadow.blur_radius.0, shadow.color.a);
            clipped(&shadow.bounds.dilate(ScaledPixels(reach)), &shadow.content_mask)
        }
        PrimitiveKind::Quad => {
            let quad = &scene.quads[index];
            clipped(&quad.bounds, &quad.content_mask)
        }
        PrimitiveKind::Path => Area::of(&scene.paths[index].clipped_bounds()),
        PrimitiveKind::Underline => {
            let underline = &scene.underlines[index];
            clipped(&underline.bounds, &underline.content_mask)
        }
        PrimitiveKind::MonochromeSprite => {
            let sprite = &scene.monochrome_sprites[index];
            clipped(
                &transformed(&sprite.bounds, &sprite.transformation),
                &sprite.content_mask,
            )
        }
        PrimitiveKind::PolychromeSprite => {
            let sprite = &scene.polychrome_sprites[index];
            clipped(&sprite.bounds, &sprite.content_mask)
        }
        PrimitiveKind::Surface => {
            let surface = &scene.surfaces[index];
            clipped(&surface.bounds, &surface.content_mask)
        }
        // Treated as covering everything: it reads what is around it and draws over it.
        PrimitiveKind::Backdrop => Area::EVERYWHERE,
    }
}

/// The rectangle around `bounds` as `monochrome_sprite_vertex` moves it (with the matrix
/// read either way, so it does not matter how the shader packs it).
fn transformed(
    bounds: &Bounds<ScaledPixels>,
    transformation: &TransformationMatrix,
) -> Bounds<ScaledPixels> {
    if *transformation == TransformationMatrix::unit() {
        return *bounds;
    }
    let [[a, b], [c, d]] = transformation.rotation_scale;
    let [tx, ty] = transformation.translation;
    let (left, top) = (bounds.origin.x.0, bounds.origin.y.0);
    let (right, bottom) = (left + bounds.size.width.0, top + bounds.size.height.0);
    let corners = [(left, top), (right, top), (left, bottom), (right, bottom)];
    let moved = corners
        .map(|(x, y)| (a * x + b * y + tx, c * x + d * y + ty))
        .into_iter()
        .chain(corners.map(|(x, y)| (a * x + c * y + tx, b * x + d * y + ty)));
    let (mut min, mut max) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for (x, y) in moved {
        min = (min.0.min(x), min.1.min(y));
        max = (max.0.max(x), max.1.max(y));
    }
    Bounds {
        origin: point(ScaledPixels(min.0), ScaledPixels(min.1)),
        size: size(ScaledPixels(max.0 - min.0), ScaledPixels(max.1 - min.1)),
    }
}

/// Whole device pixels, `right` and `bottom` excluded.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Area {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Area {
    const EMPTY: Self = Self {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    const EVERYWHERE: Self = Self {
        left: i32::MIN,
        top: i32::MIN,
        right: i32::MAX,
        bottom: i32::MAX,
    };

    /// Every pixel with a sample in `bounds`, and one more on each side against rounding.
    fn of(bounds: &Bounds<ScaledPixels>) -> Self {
        if bounds.is_empty() {
            return Self::EMPTY;
        }
        let (left, top) = (bounds.origin.x.0, bounds.origin.y.0);
        Self {
            left: (left.floor() as i32).saturating_sub(1),
            top: (top.floor() as i32).saturating_sub(1),
            right: ((left + bounds.size.width.0).ceil() as i32).saturating_add(1),
            bottom: ((top + bounds.size.height.0).ceil() as i32).saturating_add(1),
        }
    }

    fn is_empty(&self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }

    fn intersects(&self, other: &Self) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }

    fn union(&self, other: &Self) -> Self {
        if self.is_empty() {
            return *other;
        }
        if other.is_empty() {
            return *self;
        }
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    fn bounds(&self) -> Bounds<ScaledPixels> {
        Bounds {
            origin: point(ScaledPixels(self.left as f32), ScaledPixels(self.top as f32)),
            size: size(
                ScaledPixels((self.right as i64 - self.left as i64) as f32),
                ScaledPixels((self.bottom as i64 - self.top as i64) as f32),
            ),
        }
    }
}

/// The primitives placed so far, found by the cells of the frame they cover.
#[derive(Default)]
struct Grid {
    left: i32,
    top: i32,
    shift: u32,
    columns: usize,
    rows: usize,
    /// The primitives covering each cell, row by row, by their index in `placed` (kept
    /// beyond `columns * rows`, with their memory, for later frames).
    cells: Vec<Vec<u32>>,
    placed: Vec<Placed>,
    /// Counts lookups, so a primitive covering several cells counts once per lookup.
    lookup: u32,
}

struct Placed {
    area: Area,
    kind: PrimitiveKind,
    tag: u32,
    level: u32,
    /// The last lookup that met it.
    lookup: u32,
}

impl Grid {
    fn reset(&mut self, extent: Area) {
        let width = (extent.right as i64 - extent.left as i64).max(1);
        let height = (extent.bottom as i64 - extent.top as i64).max(1);
        let mut shift = CELL_SHIFT;
        while (width >> shift) >= MAX_CELLS || (height >> shift) >= MAX_CELLS {
            shift += 1;
        }
        self.left = extent.left;
        self.top = extent.top;
        self.shift = shift;
        self.columns = (width >> shift) as usize + 1;
        self.rows = (height >> shift) as usize + 1;
        let cells = self.columns * self.rows;
        if self.cells.len() < cells {
            self.cells.resize_with(cells, Vec::new);
        }
        for cell in &mut self.cells[..cells] {
            cell.clear();
        }
        self.placed.clear();
        self.lookup = 0;
    }

    /// The cells `area` covers, as ranges of columns and rows.
    fn cells(&self, area: Area) -> Option<(Range<usize>, Range<usize>)> {
        if area.is_empty() {
            return None;
        }
        let cell = |coordinate: i32, origin: i32, count: usize| {
            ((coordinate as i64 - origin as i64).max(0) >> self.shift).min(count as i64 - 1)
                as usize
        };
        let columns = cell(area.left, self.left, self.columns)
            ..cell(area.right - 1, self.left, self.columns) + 1;
        let rows =
            cell(area.top, self.top, self.rows)..cell(area.bottom - 1, self.top, self.rows) + 1;
        Some((columns, rows))
    }

    /// The lowest level a primitive of `kind` drawn on `area` can take: at or above every
    /// primitive it overlaps of a kind that comes earlier in a level, or in its own batch
    /// (same kind and tag); above every other one it overlaps.
    fn level(&mut self, area: Area, kind: PrimitiveKind, tag: u32) -> u32 {
        let Some((columns, rows)) = self.cells(area) else {
            return 0;
        };
        let needed = |placed: &Placed| {
            if !placed.area.intersects(&area) {
                0
            } else if placed.kind < kind || (placed.kind == kind && placed.tag == tag) {
                placed.level
            } else {
                placed.level + 1
            }
        };
        // A large area is quicker to check against everything than cell by cell.
        if columns.len() * rows.len() > self.placed.len() {
            return self.placed.iter().map(needed).max().unwrap_or(0);
        }
        self.lookup += 1;
        let mut level = 0;
        for row in rows {
            let cells = row * self.columns + columns.start..row * self.columns + columns.end;
            for cell in &self.cells[cells] {
                for &index in cell {
                    let placed = &mut self.placed[index as usize];
                    if placed.lookup != self.lookup {
                        placed.lookup = self.lookup;
                        level = level.max(needed(placed));
                    }
                }
            }
        }
        level
    }

    fn insert(&mut self, area: Area, kind: PrimitiveKind, tag: u32, level: u32) {
        let Some((columns, rows)) = self.cells(area) else {
            return;
        };
        let index = self.placed.len() as u32;
        self.placed.push(Placed {
            area,
            kind,
            tag,
            level,
            lookup: 0,
        });
        for row in rows {
            let cells = row * self.columns + columns.start..row * self.columns + columns.end;
            for cell in &mut self.cells[cells] {
                cell.push(index);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AtlasTextureKind, AtlasTile, Background, Hsla, MonochromeSprite, Path, Pixels,
        PrimitiveBatch, Quad, Shadow, TileId, px, scene::Backdrop,
    };

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<ScaledPixels> {
        Bounds {
            origin: point(ScaledPixels(x), ScaledPixels(y)),
            size: size(ScaledPixels(w), ScaledPixels(h)),
        }
    }

    fn unmasked() -> ContentMask<ScaledPixels> {
        ContentMask {
            bounds: rect(-10000., -10000., 20000., 20000.),
        }
    }

    fn quad(x: f32, y: f32, w: f32, h: f32) -> Quad {
        Quad {
            bounds: rect(x, y, w, h),
            content_mask: unmasked(),
            ..Default::default()
        }
    }

    /// A triangle filling the upper right half of the rectangle.
    fn path(x: f32, y: f32, w: f32, h: f32) -> Path<ScaledPixels> {
        let mut path = Path::new(point(px(x), px(y)));
        path.line_to(point(px(x + w), px(y)));
        path.line_to(point(px(x + w), px(y + h)));
        path.content_mask = ContentMask {
            bounds: crate::Bounds::<Pixels> {
                origin: point(px(-10000.), px(-10000.)),
                size: size(px(20000.), px(20000.)),
            },
        };
        path.color = Background::default();
        path.scale(1.)
    }

    fn sprite(x: f32, y: f32, w: f32, h: f32, texture: u32) -> MonochromeSprite {
        MonochromeSprite {
            order: 0,
            pad: 0,
            bounds: rect(x, y, w, h),
            content_mask: unmasked(),
            color: Hsla::default(),
            tile: AtlasTile {
                texture_id: AtlasTextureId {
                    index: texture,
                    kind: AtlasTextureKind::Monochrome,
                },
                tile_id: TileId(0),
                padding: 0,
                bounds: Default::default(),
            },
            transformation: TransformationMatrix::unit(),
        }
    }

    fn shadow(x: f32, y: f32, w: f32, h: f32, blur: f32, alpha: f32) -> Shadow {
        Shadow {
            order: 0,
            blur_radius: ScaledPixels(blur),
            bounds: rect(x, y, w, h),
            corner_radii: Default::default(),
            content_mask: unmasked(),
            color: Hsla {
                a: alpha,
                ..Default::default()
            },
        }
    }

    fn kind_and_len(batch: PrimitiveBatch) -> (PrimitiveKind, usize) {
        match batch {
            PrimitiveBatch::Shadows(shadows) => (PrimitiveKind::Shadow, shadows.len()),
            PrimitiveBatch::Quads(quads) => (PrimitiveKind::Quad, quads.len()),
            PrimitiveBatch::Paths(paths) => (PrimitiveKind::Path, paths.len()),
            PrimitiveBatch::Underlines(underlines) => (PrimitiveKind::Underline, underlines.len()),
            PrimitiveBatch::MonochromeSprites { sprites, .. } => {
                (PrimitiveKind::MonochromeSprite, sprites.len())
            }
            PrimitiveBatch::PolychromeSprites { sprites, .. } => {
                (PrimitiveKind::PolychromeSprite, sprites.len())
            }
            PrimitiveBatch::Surfaces(surfaces) => (PrimitiveKind::Surface, surfaces.len()),
            PrimitiveBatch::Backdrops(backdrops) => (PrimitiveKind::Backdrop, backdrops.len()),
        }
    }

    /// The batches the scene `build` makes as GPUI drew it before (sorted by the stacking
    /// order only), and now, with paths cut where the DirectX renderer cuts them (one
    /// level at a time), as (kind, primitives).
    fn before_and_after(
        build: impl Fn(&mut Scene),
    ) -> (Vec<(PrimitiveKind, usize)>, Vec<(PrimitiveKind, usize)>, Scene) {
        let mut before = Scene::default();
        build(&mut before);
        before.shadows.sort_by_key(|shadow| shadow.order);
        before.quads.sort_by_key(|quad| quad.order);
        before.paths.sort_by_key(|path| path.order);
        before
            .monochrome_sprites
            .sort_by_key(|sprite| (sprite.order, sprite.tile.tile_id));
        before.backdrops.sort_by_key(|backdrop| backdrop.order);
        let before_batches = before.batches().map(kind_and_len).collect();

        let mut after = Scene::default();
        build(&mut after);
        after.finish();
        let mut after_batches = Vec::new();
        for batch in after.batches() {
            if let PrimitiveBatch::Paths(paths) = batch {
                for level in paths.chunk_by(|a, b| a.order == b.order) {
                    after_batches.push((PrimitiveKind::Path, level.len()));
                }
            } else {
                after_batches.push(kind_and_len(batch));
            }
        }
        (before_batches, after_batches, after)
    }

    fn count(batches: &[(PrimitiveKind, usize)], kind: PrimitiveKind) -> usize {
        batches.iter().filter(|(k, _)| *k == kind).count()
    }

    #[test]
    fn overlapping_primitives_keep_their_order() {
        let (before, after, scene) = before_and_after(|scene| {
            scene.insert_primitive(quad(0., 0., 100., 100.));
            scene.insert_primitive(path(10., 10., 50., 50.));
            scene.insert_primitive(quad(20., 20., 10., 10.));
            scene.insert_primitive(path(15., 15., 20., 20.));
        });
        assert_eq!(after, before);
        assert_eq!(scene.path_units.len(), 2);
        assert_eq!(scene.path_composites.len(), 2);
    }

    /// Many separate drawings at different depths, as in the app: cards over a
    /// background, each a stack of quads with a shadow, a picture (paths) and a caption
    /// (glyphs from two atlas textures).
    fn cards(scene: &mut Scene) {
        scene.insert_primitive(quad(0., 0., 2000., 1000.));
        for card in 0..40 {
            let (x, y) = ((card % 10) as f32 * 150., (card / 10) as f32 * 250.);
            for _ in 0..card % 3 {
                scene.insert_primitive(quad(x, y, 140., 240.));
            }
            scene.insert_primitive(shadow(x, y, 140., 240., 8., 0.2));
            scene.insert_primitive(quad(x, y, 140., 240.));
            for piece in 0..12 {
                let offset = (piece % 4) as f32 * 3.;
                scene.insert_primitive(path(x + 10. + offset, y + 10. + offset, 100., 100.));
            }
            for glyph in 0..6 {
                let texture = (card + glyph) as u32 % 2;
                let x = x + 10. + glyph as f32 * 12.;
                scene.insert_primitive(sprite(x, y + 200., 10., 14., texture));
            }
        }
    }

    #[test]
    fn separate_drawings_share_batches() {
        let (before, after, scene) = before_and_after(cards);
        println!(
            "cards: {} batches ({} of paths) before, {} ({} of paths) after",
            before.len(),
            count(&before, PrimitiveKind::Path),
            after.len(),
            count(&after, PrimitiveKind::Path),
        );
        assert!(count(&after, PrimitiveKind::Path) <= count(&before, PrimitiveKind::Path));
        assert!(after.len() * 4 <= before.len());
        // Each card's picture is still rasterized and composited on its own.
        assert!(scene.path_units.len() >= 40);
    }

    #[test]
    fn relevel_is_quick() {
        // About what the app draws in a busy frame: cards, and lines of text over panels.
        let build = |scene: &mut Scene| {
            cards(scene);
            for line in 0..40 {
                let y = 1000. + line as f32 * 16.;
                scene.insert_primitive(quad(0., y, 800., 16.));
                scene.push_layer(rect(0., y, 800., 16.));
                for glyph in 0..20 {
                    let x = glyph as f32 * 9.;
                    scene.insert_primitive(sprite(x, y, 8., 12., glyph % 3));
                }
                scene.pop_layer();
            }
        };
        let mut scene = Scene::default();
        let mut times = Vec::new();
        for _ in 0..20 {
            scene.clear();
            build(&mut scene);
            let started = std::time::Instant::now();
            scene.finish();
            times.push(started.elapsed());
        }
        times.sort();
        println!(
            "relevel: {} primitives in {:?} (median of 20; validated too in debug)",
            scene.len(),
            times[10]
        );
    }

    #[test]
    fn overlapping_paths_of_separate_batches_stay_apart() {
        let (before, after, scene) = before_and_after(|scene| {
            scene.insert_primitive(path(0., 0., 50., 50.));
            // Elsewhere, so it does not separate the paths by itself...
            scene.insert_primitive(quad(500., 500., 10., 10.));
            scene.insert_primitive(quad(500., 500., 10., 10.));
            // ...but between them in the former order.
            scene.insert_primitive(path(20., 20., 50., 50.));
        });
        assert_eq!(before.len(), 4);
        // One level, composited unit by unit, in the former order.
        assert_eq!(after, [(PrimitiveKind::Quad, 2), (PrimitiveKind::Path, 2)]);
        let units = &scene.path_units;
        assert_eq!(units.len(), 2);
        assert_eq!(units[0].order, units[1].order);
        assert!(units[0].bounds.origin.x < units[1].bounds.origin.x);
    }

    #[test]
    fn sprites_of_other_textures_keep_their_order() {
        let (before, after, scene) = before_and_after(|scene| {
            scene.push_layer(rect(0., 0., 100., 100.));
            scene.insert_primitive(sprite(0., 0., 10., 10., 0));
            scene.insert_primitive(sprite(5., 0., 10., 10., 1));
            scene.insert_primitive(sprite(50., 0., 10., 10., 0));
            scene.pop_layer();
        });
        assert_eq!(before.len(), 3);
        assert_eq!(after.len(), 2);
        let textures = scene
            .monochrome_sprites
            .iter()
            .map(|sprite| sprite.tile.texture_id.index)
            .collect::<Vec<_>>();
        assert_eq!(textures, [0, 0, 1]);
    }

    #[test]
    fn faint_shadows_reach_less_far() {
        assert_eq!(shadow_reach(10., 1.), 30.);
        assert_eq!(shadow_reach(10., 0.), 1.25);
        assert!(shadow_reach(10., 0.1) < shadow_reach(10., 0.5));
        let (before, after, _) = before_and_after(|scene| {
            scene.insert_primitive(shadow(0., 0., 100., 100., 40., 0.05));
            // Within three blur radii, but beyond where such a faint shadow shows.
            scene.insert_primitive(quad(210., 0., 10., 10.));
            scene.insert_primitive(shadow(0., 0., 100., 100., 40., 0.05));
        });
        assert_eq!(before.len(), 3);
        assert_eq!(after.len(), 2);
    }

    #[test]
    fn backdrops_stay_between_what_was_before_and_after() {
        let (before, after, _) = before_and_after(|scene| {
            scene.insert_primitive(quad(0., 0., 10., 10.));
            scene.insert_primitive(quad(900., 900., 10., 10.));
            scene.insert_primitive(Backdrop {
                bounds: rect(5., 5., 10., 10.),
                content_mask: unmasked(),
                ..Default::default()
            });
            scene.insert_primitive(quad(8., 8., 10., 10.));
            scene.insert_primitive(quad(950., 950., 10., 10.));
        });
        assert_eq!(
            before,
            [
                (PrimitiveKind::Quad, 3),
                (PrimitiveKind::Backdrop, 1),
                (PrimitiveKind::Quad, 1),
            ]
        );
        assert_eq!(after, before);
    }
}
