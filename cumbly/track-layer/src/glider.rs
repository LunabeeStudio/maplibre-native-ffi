//! The glider: a flat disc in screen space, at a position and an altitude.

use core::mem::offset_of;

use bytemuck::{Pod, Zeroable};
use mln_plugin::{
    AttributeDesc, AttributeFormat, BlockDesc, BlockMember, BlockMemberType, BufferDesc,
    BufferKind, ColorMode, CullFaceMode, DrawMode, DrawRange, Host, Mesh, MeshDesc, Program,
    ProgramDesc, ProjectionMode, ProjectionVariant, Resources, Result, ShaderStages, Variants,
    VertexAttribute, VertexBinding, WgslSource,
};

use crate::program::DRAW_STRIDE;
use crate::wgsl;

/// What one draw of the disc takes.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct GliderDraw {
    /// The disc's center, in the units of the draw's tile.
    pub(crate) origin: [f32; 2],
    /// The frame's size, in device pixels.
    pub(crate) viewport: [f32; 2],
    /// Meters above sea level.
    pub(crate) altitude: f32,
    /// The radius of the fill, in device pixels.
    pub(crate) fill_radius: f32,
    /// The radius of the fill and its outline, in device pixels.
    pub(crate) outer_radius: f32,
    pub(crate) pad: f32,
    /// Premultiplied.
    pub(crate) fill: [f32; 4],
    /// Premultiplied.
    pub(crate) outline: [f32; 4],
}

/// How the properties size and color the disc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GliderStyle {
    /// The fill's diameter, in CSS pixels.
    pub(crate) diameter: f32,
    /// The outline's width outside the fill, in CSS pixels.
    pub(crate) outline_width: f32,
    /// Premultiplied.
    pub(crate) fill: [f32; 4],
    /// Premultiplied.
    pub(crate) outline: [f32; 4],
}

impl GliderDraw {
    /// A draw of the disc with `style` at `origin` and `altitude`, on a frame
    /// of `viewport` device pixels at `pixel_ratio`; `None` where nothing of it
    /// would show, since the fill and the outline have no size. Without an
    /// outline the disc has the fill's color all the way to its edge, and
    /// without a fill an outline is a disc of its own color.
    pub(crate) fn new(
        style: GliderStyle,
        pixel_ratio: f32,
        origin: [f32; 2],
        altitude: f32,
        viewport: [f32; 2],
    ) -> Option<Self> {
        let fill_radius = style.diameter.max(0.0) * pixel_ratio / 2.0;
        let outline_width = style.outline_width.max(0.0) * pixel_ratio;
        (fill_radius + outline_width > 0.0).then_some(Self {
            origin,
            viewport,
            altitude,
            fill_radius,
            outer_radius: fill_radius + outline_width,
            pad: 0.0,
            fill: style.fill,
            outline: if outline_width > 0.0 {
                style.outline
            } else {
                style.fill
            },
        })
    }
}

const CORNERS: [[i16; 2]; 4] = [[-1, -1], [1, -1], [-1, 1], [1, 1]];

/// Makes the mesh of the disc's quad, whose corners the shader scales to the
/// disc's size.
pub(crate) fn make_quad(
    res: &mut Resources<'_>,
    program: &Program,
    variant: ProjectionVariant,
) -> Result<Mesh> {
    let stride = size_of::<[i16; 2]>() as u32;
    let vertices = res.create_vertices(bytemuck::cast_slice(&CORNERS), CORNERS.len(), stride)?;
    let indexes = res.create_indexes(&[0, 1, 2, 1, 2, 3])?;
    let attributes = [VertexAttribute::new("corner", AttributeFormat::Short2, 0)];
    let bindings = [VertexBinding {
        buffer: &vertices,
        stride,
        first_vertex: 0,
        attributes: &attributes,
    }];
    res.create_mesh(&MeshDesc {
        program,
        projection_variant: variant,
        extra_defines: &[],
        paint_attributes: None,
        color_mode: ColorMode::AlphaBlended,
        cull_face_mode: CullFaceMode::DISABLED,
        draw_mode: DrawMode::Triangles,
        vertex_bindings: &bindings,
        vertex_count: CORNERS.len(),
        instance_bindings: &[],
        indexes: &indexes,
        ranges: &[DrawRange::indexes(6)],
        textures: &[],
    })
}

pub(crate) fn create_program(host: &Host<'_>) -> Result<Program> {
    let members = [
        BlockMember::new(
            "origin",
            BlockMemberType::Vec2,
            offset_of!(GliderDraw, origin) as u32,
        ),
        BlockMember::new(
            "viewport",
            BlockMemberType::Vec2,
            offset_of!(GliderDraw, viewport) as u32,
        ),
        BlockMember::new(
            "altitude",
            BlockMemberType::Float,
            offset_of!(GliderDraw, altitude) as u32,
        ),
        BlockMember::new(
            "fill_radius",
            BlockMemberType::Float,
            offset_of!(GliderDraw, fill_radius) as u32,
        ),
        BlockMember::new(
            "outer_radius",
            BlockMemberType::Float,
            offset_of!(GliderDraw, outer_radius) as u32,
        ),
        BlockMember::new(
            "pad",
            BlockMemberType::Float,
            offset_of!(GliderDraw, pad) as u32,
        ),
        BlockMember::new(
            "fill",
            BlockMemberType::Vec4,
            offset_of!(GliderDraw, fill) as u32,
        ),
        BlockMember::new(
            "outline",
            BlockMemberType::Vec4,
            offset_of!(GliderDraw, outline) as u32,
        ),
    ];
    let buffers = [BufferDesc {
        name: "drawableVector",
        kind: BufferKind::Storage,
        slot: 0,
        stages: ShaderStages::Vertex,
        variants: Variants::All,
        block: Some(BlockDesc {
            name: "GliderDraw",
            byte_size: size_of::<GliderDraw>() as u32,
            members: &members,
        }),
        storage_stride: DRAW_STRIDE,
    }];
    let attributes = [AttributeDesc::new("corner", AttributeFormat::Short2)];

    host.create_program(&ProgramDesc {
        name: "GliderShader",
        buffers: &buffers,
        paint_params: None,
        projection: ProjectionMode::PerDraw,
        attributes: &attributes,
        instance_attributes: &[],
        textures: &[],
        properties: &[],
        wgsl: Some(WgslSource {
            vertex: wgsl::GLIDER_VERTEX,
            fragment: wgsl::GLIDER_FRAGMENT,
            prelude: wgsl::COMMON,
        }),
        msl: None,
        glsl: None,
        glsl_es: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::program::TrackDraw;

    const STYLE: GliderStyle = GliderStyle {
        diameter: 12.0,
        outline_width: 2.0,
        fill: [1.0; 4],
        outline: [0.0, 0.0, 1.0, 1.0],
    };

    fn draw(style: GliderStyle, pixel_ratio: f32) -> Option<GliderDraw> {
        GliderDraw::new(style, pixel_ratio, [0.0; 2], 0.0, [100.0; 2])
    }

    #[test]
    fn the_fill_has_the_diameter_and_the_outline_goes_outside_it() {
        let draw = draw(STYLE, 1.0).unwrap();
        assert_eq!((6.0, 8.0), (draw.fill_radius, draw.outer_radius));
    }

    #[test]
    fn sizes_are_css_pixels_times_the_pixel_ratio() {
        let draw = draw(STYLE, 2.0).unwrap();
        assert_eq!((12.0, 16.0), (draw.fill_radius, draw.outer_radius));
    }

    #[test]
    fn a_disc_without_size_is_not_drawn() {
        for (diameter, outline_width) in [(0.0, 0.0), (-3.0, -1.0), (-3.0, 0.0), (0.0, -2.0)] {
            let style = GliderStyle {
                diameter,
                outline_width,
                ..STYLE
            };
            assert_eq!(None, draw(style, 2.0), "{diameter} {outline_width}");
        }
    }

    #[test]
    fn an_outline_alone_is_a_disc_of_its_own() {
        let style = GliderStyle {
            diameter: 0.0,
            ..STYLE
        };
        let draw = draw(style, 2.0).unwrap();
        assert_eq!((0.0, 4.0), (draw.fill_radius, draw.outer_radius));
    }

    #[test]
    fn a_fill_alone_is_drawn() {
        let style = GliderStyle {
            outline_width: 0.0,
            ..STYLE
        };
        assert!(draw(style, 1.0).is_some());
    }

    #[test]
    fn without_an_outline_the_disc_is_the_fills_color() {
        let style = GliderStyle {
            outline_width: 0.0,
            ..STYLE
        };
        assert_eq!(STYLE.fill, draw(style, 1.0).unwrap().outline);
        assert_eq!(STYLE.outline, draw(STYLE, 1.0).unwrap().outline);
    }

    #[test]
    fn the_draw_block_fills_the_stride_of_the_draw_buffer() {
        assert_eq!(DRAW_STRIDE as usize, size_of::<GliderDraw>());
        assert!(size_of::<TrackDraw>() <= DRAW_STRIDE as usize);
    }
}
