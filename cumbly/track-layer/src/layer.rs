//! The `studio.lunabee.track` layer plugin implementation.

use mln_plugin::{
    Color, ColorMode, CullFaceMode, DepthMode, DrawGroup, DrawMode, DrawOptions, DrawRange, Draws,
    Error, EvaluateCx, EvaluatedLayer, Evaluation, Frame, FrameInfo, Host, IndexBuffer, LatLng,
    LayerDesc, LayerInput, LayerInstance, LayerPlugin, Mesh, MeshDesc, PrepareCx, Program,
    ProjectionVariant, PropertyDefault, PropertyDesc, RenderPasses, Resources, Result, TerrainMode,
    TileOrder, TileTransform, VertexAttribute, VertexBinding, VertexBuffer,
};

use core::ops::Range;

use crate::anchor::{Anchor, wraps};
use crate::glider::{self, GliderDraw, GliderStyle};
use crate::points::{Point, Track, cuts, world_position};
use crate::program::{self, TrackDraw, TrackStyle, VERTEX_ATTRIBUTES, Vertex};

/// The style layer type name for [`TrackLayerPlugin`].
pub const LAYER_TYPE: &str = "studio.lunabee.track";

pub(crate) const SLOT_POINTS: u32 = 0;
pub(crate) const SLOT_VISIBLE: u32 = 1;
pub(crate) const SLOT_WIDTH: u32 = 2;
pub(crate) const SLOT_ALTITUDE_SCALE: u32 = 3;
pub(crate) const SLOT_PROGRESS: u32 = 4;
pub(crate) const SLOT_UNFLOWN_OPACITY: u32 = 5;
pub(crate) const SLOT_GLIDER_VISIBLE: u32 = 6;
pub(crate) const SLOT_GLIDER_POSITION: u32 = 7;
pub(crate) const SLOT_GLIDER_ALTITUDE: u32 = 8;
pub(crate) const SLOT_GLIDER_DIAMETER: u32 = 9;
pub(crate) const SLOT_GLIDER_OUTLINE_WIDTH: u32 = 10;
pub(crate) const SLOT_GLIDER_COLOR: u32 = 11;
pub(crate) const SLOT_GLIDER_OUTLINE_COLOR: u32 = 12;

const GLIDER_OUTLINE_COLOR: Color = Color::rgba(19.0 / 255.0, 53.0 / 255.0, 94.0 / 255.0, 1.0);

/// The points of the line that one mesh holds: a mesh's indexes are `u16`, so
/// it has at most 65 535 vertices, four for each segment.
const MESH_POINTS: usize = 16_384;

/// How far, in world units east or south, a mesh reaches from its first point
/// unless a single segment is longer, about 10 km at the equator. Offsets and
/// the draw's matrix lose precision with their distance from the mesh's
/// origin: from 100 km away at zoom 22 a pixel moves with the camera, while
/// within the reach a mesh stays under a tenth of one.
const MESH_REACH: f64 = 1.0 / 4096.0;

/// The vertices of one segment: two at each end.
const SEGMENT_VERTICES: usize = 4;

const PROPERTIES: &[PropertyDesc<'static>] = &[
    PropertyDesc::paint("track-points", PropertyDefault::String("")),
    PropertyDesc::paint("track-visible", PropertyDefault::Bool(true)),
    PropertyDesc::paint("track-width", PropertyDefault::Float(3.0)),
    PropertyDesc::paint("track-altitude-scale", PropertyDefault::Float(1.0)),
    PropertyDesc::paint("track-progress", PropertyDefault::Float(1.0)),
    PropertyDesc::paint("track-unflown-opacity", PropertyDefault::Float(0.4)),
    PropertyDesc::paint("glider-visible", PropertyDefault::Bool(false)),
    PropertyDesc::paint(
        "glider-position",
        PropertyDefault::LatLng(LatLng::new(0.0, 0.0)),
    ),
    PropertyDesc::paint("glider-altitude", PropertyDefault::Float(0.0)),
    PropertyDesc::paint("glider-diameter", PropertyDefault::Float(12.0)),
    PropertyDesc::paint("glider-outline-width", PropertyDefault::Float(2.0)),
    PropertyDesc::paint("glider-color", PropertyDefault::Color(Color::WHITE)),
    PropertyDesc::paint(
        "glider-outline-color",
        PropertyDefault::Color(GLIDER_OUTLINE_COLOR),
    ),
];

/// Layer plugin for `studio.lunabee.track`.
///
/// Register it on an in-process registry with
/// `RegistryBuilder::add_layer_plugin(TrackLayerPlugin::new())` or over the C
/// Plugin ABI with
/// `mln_plugin_c::RegistryBuilder::register_layer(TrackLayerPlugin::new())`.
#[derive(Debug, Default)]
pub struct TrackLayerPlugin {
    programs: Option<Programs>,
}

#[derive(Clone, Debug)]
struct Programs {
    line: Program,
    glider: Program,
}

impl TrackLayerPlugin {
    /// Creates an uninitialized `studio.lunabee.track` plugin ready to
    /// register.
    #[must_use]
    pub const fn new() -> Self {
        Self { programs: None }
    }
}

/// The buffers of one mesh of the line.
struct Piece {
    /// The mesh's first point, which its vertices' offsets are from, in world
    /// units wrapped into the first world copy.
    origin: [f64; 2],
    vertices: VertexBuffer,
    indexes: IndexBuffer,
    index_count: u32,
    vertex_count: usize,
}

/// Per-layer render-thread instance for [`TrackLayerPlugin`].
pub struct TrackLayerInstance {
    programs: Programs,
    text: String,
    track: Track,
    pieces: Option<Vec<Piece>>,
    meshes: Option<(ProjectionVariant, Vec<Mesh>)>,
    disc: Option<(ProjectionVariant, Mesh)>,
}

/// Which parts of the layer draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Parts {
    line: bool,
    glider: bool,
}

impl Parts {
    /// The line draws from two points on while it is visible, and the glider
    /// draws while it is visible, whatever the line does.
    fn of(points: usize, track_visible: bool, glider_visible: bool) -> Self {
        Self {
            line: points > 1 && track_visible,
            glider: glider_visible,
        }
    }

    fn passes(self) -> RenderPasses {
        if self.line || self.glider {
            RenderPasses::TRANSLUCENT
        } else {
            RenderPasses::NONE
        }
    }
}

/// What the parts of one frame draw with.
struct Scene<'a> {
    evaluated: EvaluatedLayer<'a>,
    frame: Frame<'a>,
    info: FrameInfo,
    integer_zoom: u8,
    wraps: Vec<i32>,
    variant: ProjectionVariant,
    depth: DepthMode,
}

impl Scene<'_> {
    fn options(&self, order: i64) -> DrawOptions {
        DrawOptions {
            order,
            depth: self.depth,
            ..DrawOptions::default()
        }
    }

    /// Pushes `mesh`, with `block`, in each world copy of the anchor's tile.
    fn push(
        &self,
        main: &mut DrawGroup<'_>,
        mesh: &Mesh,
        anchor: &Anchor,
        order: i64,
        block: &[u8],
    ) {
        for &wrap in &self.wraps {
            let tile = anchor.tile(wrap);
            let Ok(projection) = self.frame.tile_projection(tile, TileTransform::default()) else {
                continue;
            };
            let _ = main.push_at(mesh, tile, &projection, self.options(order), &[block]);
        }
    }
}

impl TrackLayerInstance {
    /// Decodes `text` unless it is the string that the instance decoded last.
    fn sync(&mut self, text: &str) {
        if text == self.text {
            return;
        }
        text.clone_into(&mut self.text);
        self.pieces = None;
        self.meshes = None;
        self.track = match Track::parse(text) {
            Ok(track) => track,
            Err(error) => {
                report(&error);
                Track::default()
            }
        };
    }

    fn make_pieces(&self, res: &mut Resources<'_>) -> Result<Vec<Piece>> {
        let points = &self.track.points;
        cuts(points, MESH_POINTS, MESH_REACH)
            .into_iter()
            .map(|cut| {
                let origin = points[cut.start].wrapped();
                let vertices = vertices(points, &cut);
                let indexes = indexes(cut.len());
                Ok(Piece {
                    origin,
                    vertices: res.create_vertices(
                        bytemuck::cast_slice(&vertices),
                        vertices.len(),
                        size_of::<Vertex>() as u32,
                    )?,
                    indexes: res.create_indexes(&indexes)?,
                    index_count: indexes.len() as u32,
                    vertex_count: vertices.len(),
                })
            })
            .collect()
    }

    fn make_mesh(
        &self,
        res: &mut Resources<'_>,
        piece: &Piece,
        variant: ProjectionVariant,
    ) -> Result<Mesh> {
        let attributes = VERTEX_ATTRIBUTES
            .map(|(name, format, offset)| VertexAttribute::new(name, format, offset as u32));
        let bindings = [VertexBinding {
            buffer: &piece.vertices,
            stride: size_of::<Vertex>() as u32,
            first_vertex: 0,
            attributes: &attributes,
        }];
        res.create_mesh(&MeshDesc {
            program: &self.programs.line,
            projection_variant: variant,
            extra_defines: &[],
            paint_attributes: None,
            color_mode: ColorMode::AlphaBlended,
            cull_face_mode: CullFaceMode::DISABLED,
            draw_mode: DrawMode::Triangles,
            vertex_bindings: &bindings,
            vertex_count: piece.vertex_count,
            instance_bindings: &[],
            indexes: &piece.indexes,
            ranges: &[DrawRange::indexes(piece.index_count)],
            textures: &[],
        })
    }
}

impl LayerPlugin for TrackLayerPlugin {
    type Instance = TrackLayerInstance;

    fn desc(&self) -> LayerDesc<'_> {
        LayerDesc {
            name: LAYER_TYPE,
            input: LayerInput::Frame,
            tile_order: TileOrder::ById,
            terrain_mode: TerrainMode::Flat,
            is_volume: true,
            properties: PROPERTIES,
            reports_content_elevation: false,
            reads_style_images: false,
            participates_in_placement: false,
        }
    }

    fn init(&mut self, host: &Host<'_>) -> Result<()> {
        self.programs = Some(Programs {
            line: program::create_program(host)?,
            glider: glider::create_program(host)?,
        });
        Ok(())
    }

    fn create_instance(&self, _evaluated: EvaluatedLayer<'_>) -> Result<Self::Instance> {
        let programs = self.programs.clone().ok_or_else(|| {
            Error::invalid_state("TrackLayerPlugin::init must run before create_instance")
        })?;
        Ok(TrackLayerInstance {
            programs,
            text: String::new(),
            track: Track::default(),
            pieces: None,
            meshes: None,
            disc: None,
        })
    }
}

impl LayerInstance for TrackLayerInstance {
    type TileResources = ();

    fn evaluate(&mut self, cx: EvaluateCx<'_>) -> Evaluation {
        let evaluated = cx.evaluated();
        self.sync(evaluated.paint_str(SLOT_POINTS).unwrap_or_default());
        Evaluation::passes(self.parts(evaluated).passes())
    }

    fn prepare(&mut self, cx: &mut PrepareCx<'_, Self::TileResources>, draws: &mut Draws<'_>) {
        let evaluated = cx.evaluated();
        self.sync(evaluated.paint_str(SLOT_POINTS).unwrap_or_default());
        let parts = self.parts(evaluated);
        let frame = cx.frame();
        let view = frame.view();
        let view_info = view.info();
        if view_info.is_globe || parts.passes() == RenderPasses::NONE {
            return;
        }
        let info = frame.info();
        let scene = Scene {
            evaluated,
            frame,
            info,
            integer_zoom: view_info.integer_zoom,
            wraps: wraps(view),
            variant: cx.projection_variant(),
            depth: if info.terrain {
                DepthMode::Volume { write: false }
            } else {
                DepthMode::Off
            },
        };
        let mut res = cx.resources();
        let mut main = draws.main();
        if parts.line {
            self.draw_line(&mut res, &scene, &mut main);
        }
        if parts.glider {
            self.draw_glider(&mut res, &scene, &mut main);
        }
    }
}

impl TrackLayerInstance {
    fn parts(&self, evaluated: EvaluatedLayer<'_>) -> Parts {
        Parts::of(
            self.track.points.len(),
            evaluated.paint_bool(SLOT_VISIBLE).unwrap_or(true),
            evaluated.paint_bool(SLOT_GLIDER_VISIBLE).unwrap_or(false),
        )
    }

    fn draw_line(&mut self, res: &mut Resources<'_>, scene: &Scene<'_>, main: &mut DrawGroup<'_>) {
        if self.pieces.is_none() {
            self.pieces = self.make_pieces(res).ok();
        }
        let Some(pieces) = &self.pieces else {
            return;
        };
        if !matches!(&self.meshes, Some((v, _)) if *v == scene.variant) {
            self.meshes = pieces
                .iter()
                .map(|piece| self.make_mesh(res, piece, scene.variant))
                .collect::<Result<Vec<_>>>()
                .ok()
                .map(|meshes| (scene.variant, meshes));
        }
        let Some((_, meshes)) = &self.meshes else {
            return;
        };

        let evaluated = scene.evaluated;
        let style = TrackStyle {
            width: evaluated.paint_f32(SLOT_WIDTH).unwrap_or(3.0),
            altitude_scale: evaluated.paint_f32(SLOT_ALTITUDE_SCALE).unwrap_or(1.0),
            progress: evaluated.paint_f32(SLOT_PROGRESS).unwrap_or(1.0),
            unflown_opacity: evaluated.paint_f32(SLOT_UNFLOWN_OPACITY).unwrap_or(0.4),
        };
        for (piece, mesh) in pieces.iter().zip(meshes) {
            let anchor = Anchor::new(scene.integer_zoom, piece.origin);
            let draw = TrackDraw::new(
                &anchor,
                style,
                scene.info.pixel_ratio,
                [scene.info.width as f32, scene.info.height as f32],
            );
            scene.push(main, mesh, &anchor, 0, bytemuck::bytes_of(&draw));
        }
    }

    fn draw_glider(
        &mut self,
        res: &mut Resources<'_>,
        scene: &Scene<'_>,
        main: &mut DrawGroup<'_>,
    ) {
        if !matches!(&self.disc, Some((v, _)) if *v == scene.variant) {
            self.disc = glider::make_quad(res, &self.programs.glider, scene.variant)
                .ok()
                .map(|mesh| (scene.variant, mesh));
        }
        let Some((_, mesh)) = &self.disc else {
            return;
        };

        let evaluated = scene.evaluated;
        let position = evaluated
            .paint_lat_lng(SLOT_GLIDER_POSITION)
            .unwrap_or_default();
        let anchor = Anchor::new(
            scene.integer_zoom,
            world_position(position.longitude, position.latitude),
        );
        let altitude = evaluated.paint_f32(SLOT_GLIDER_ALTITUDE).unwrap_or(0.0)
            * evaluated.paint_f32(SLOT_ALTITUDE_SCALE).unwrap_or(1.0);
        let color = |slot, default: Color| {
            evaluated
                .paint_color(slot)
                .unwrap_or(default)
                .to_premultiplied()
        };
        let style = GliderStyle {
            diameter: evaluated.paint_f32(SLOT_GLIDER_DIAMETER).unwrap_or(12.0),
            outline_width: evaluated
                .paint_f32(SLOT_GLIDER_OUTLINE_WIDTH)
                .unwrap_or(2.0),
            fill: color(SLOT_GLIDER_COLOR, Color::WHITE),
            outline: color(SLOT_GLIDER_OUTLINE_COLOR, GLIDER_OUTLINE_COLOR),
        };
        let Some(draw) = GliderDraw::new(
            style,
            scene.info.pixel_ratio,
            anchor.origin,
            altitude,
            [scene.info.width as f32, scene.info.height as f32],
        ) else {
            return;
        };
        scene.push(main, mesh, &anchor, 1, bytemuck::bytes_of(&draw));
    }
}

/// The vertices of the mesh of `cut`, the range of `points` it holds: four for
/// each segment, two at each of its ends on either side of the line, with the
/// neighbours that the line has there, wherever the mesh is cut, and offsets
/// from the mesh's first point.
fn vertices(points: &[Point], cut: &Range<usize>) -> Vec<Vertex> {
    let origin = points[cut.start].world;
    let at = |index: usize| {
        let point = &points[index.min(points.len() - 1)];
        let [east, south] = point.offset_from(origin);
        [east, south, point.altitude]
    };
    let mut vertices = Vec::with_capacity(cut.len().saturating_sub(1) * SEGMENT_VERTICES);
    for start in cut.start..cut.end.saturating_sub(1) {
        for (index, partner, end) in [(start, start + 1, 0.0), (start + 1, start, 1.0)] {
            let (point, partner) = (&points[index], &points[partner]);
            for side in [-1.0, 1.0] {
                vertices.push(Vertex {
                    current: at(index),
                    previous: at(index.saturating_sub(1)),
                    next: at(index + 1),
                    color: point.color,
                    side,
                    fraction: point.fraction,
                    end,
                    partner_color: partner.color,
                    partner_fraction: partner.fraction,
                });
            }
        }
    }
    vertices
}

/// The triangles of the line's segments, two for each.
fn indexes(points: usize) -> Vec<u16> {
    (0..points.saturating_sub(1))
        .flat_map(|index| {
            let first = (index * SEGMENT_VERTICES) as u16;
            [first, first + 1, first + 2, first + 1, first + 3, first + 2]
        })
        .collect()
}

/// `mln_plugin` has no way to log, so an invalid `track-points` goes through
/// `tracing`, which the C Plugin ABI host forwards to its log callback, once
/// for each value.
fn report(error: &crate::points::TrackError) {
    tracing::error!("{LAYER_TYPE}: {error}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f32) -> Point {
        Point {
            world: [f64::from(x), 0.0],
            altitude: 0.0,
            color: [0; 4],
            fraction: 0.0,
        }
    }

    fn whole(points: &[Point]) -> Vec<Vertex> {
        vertices(points, &(0..points.len()))
    }

    #[test]
    fn a_segment_has_a_vertex_pair_at_each_end_that_holds_the_neighbours() {
        let vertices = whole(&[point(0.0), point(1.0), point(2.0)]);
        assert_eq!(8, vertices.len());
        assert_eq!(
            vec![-1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0],
            vertices.iter().map(|v| v.side).collect::<Vec<_>>()
        );
        assert_eq!(
            vec![0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0],
            vertices.iter().map(|v| v.end).collect::<Vec<_>>()
        );
        let neighbours = |v: &Vertex| (v.previous, v.current, v.next);
        assert_eq!(
            ([0.0; 3], [0.0; 3], [1.0, 0.0, 0.0]),
            neighbours(&vertices[0])
        );
        assert_eq!(
            ([0.0; 3], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]),
            neighbours(&vertices[2])
        );
        assert_eq!(
            ([0.0; 3], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]),
            neighbours(&vertices[4])
        );
        assert_eq!(
            ([1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 0.0, 0.0]),
            neighbours(&vertices[7])
        );
    }

    #[test]
    fn a_segment_is_two_triangles_between_two_pairs() {
        assert_eq!(Vec::<u16>::new(), indexes(1));
        assert_eq!(vec![0, 1, 2, 1, 3, 2, 4, 5, 6, 5, 7, 6], indexes(3));
    }

    #[test]
    fn the_longest_mesh_fits_the_indexes() {
        let last = indexes(MESH_POINTS).into_iter().max().unwrap();
        assert_eq!((MESH_POINTS - 1) * SEGMENT_VERTICES - 1, usize::from(last));
    }

    #[test]
    fn a_mesh_cut_keeps_the_neighbours_across_it_and_takes_its_offsets_from_its_first_point() {
        let points: Vec<Point> = (0..9).map(|i| point(i as f32 * i as f32)).collect();
        let cuts = cuts(&points, 5, 1e9);
        assert_eq!(vec![0..5, 4..9], cuts);
        let (first, second) = (vertices(&points, &cuts[0]), vertices(&points, &cuts[1]));
        assert_eq!(16, first.len());
        assert_eq!(16, second.len());
        let joining = &first[first.len() - SEGMENT_VERTICES..];
        assert_eq!([3.0 * 3.0, 0.0, 0.0], joining[0].current);
        assert_eq!([4.0 * 4.0, 0.0, 0.0], joining[2].current);
        assert_eq!([5.0 * 5.0, 0.0, 0.0], joining[2].next);
        assert_eq!([0.0; 3], second[0].current);
        assert_eq!([3.0 * 3.0 - 16.0, 0.0, 0.0], second[0].previous);
        assert_eq!([5.0 * 5.0 - 16.0, 0.0, 0.0], second[0].next);
    }

    #[test]
    fn the_line_needs_two_points_and_its_visibility() {
        assert!(!Parts::of(0, true, false).line);
        assert!(!Parts::of(1, true, false).line);
        assert!(Parts::of(2, true, false).line);
        assert!(!Parts::of(2, false, false).line);
    }

    #[test]
    fn the_glider_draws_whatever_the_line_does() {
        for (points, track_visible) in [(0, true), (1, true), (5, true), (5, false)] {
            assert!(Parts::of(points, track_visible, true).glider);
            assert!(!Parts::of(points, track_visible, false).glider);
        }
    }

    #[test]
    fn the_layer_has_passes_while_a_part_draws() {
        assert_eq!(RenderPasses::NONE, Parts::of(0, true, false).passes());
        assert_eq!(RenderPasses::NONE, Parts::of(5, false, false).passes());
        assert_eq!(RenderPasses::TRANSLUCENT, Parts::of(0, true, true).passes());
        assert_eq!(
            RenderPasses::TRANSLUCENT,
            Parts::of(5, false, true).passes()
        );
        assert_eq!(
            RenderPasses::TRANSLUCENT,
            Parts::of(5, true, false).passes()
        );
    }
}
