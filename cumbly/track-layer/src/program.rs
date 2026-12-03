//! The shader program and draw block layout of the track.

use core::mem::offset_of;

use bytemuck::{Pod, Zeroable};
use mln_plugin::{
    AttributeDesc, AttributeFormat, BlockDesc, BlockMember, BlockMemberType, BufferDesc,
    BufferKind, Host, Program, ProgramDesc, ProjectionMode, Result, ShaderStages, Variants,
    WgslSource,
};

use crate::anchor::Anchor;
use crate::wgsl;

/// The stride of the draw blocks' storage buffer: a group's draws share one
/// buffer whatever their program, so the programs of the line and of the
/// glider give its elements the same size.
pub(crate) const DRAW_STRIDE: u32 = 64;

/// One vertex of the line: one end of one segment, with the point there, its
/// neighbours' positions, which side of the line it is on, and how far along
/// the line the point is. Each segment has four vertices of its own, so that
/// the shader knows the segment's other end: it cuts a segment at the near
/// plane, or drops it, by that end.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct Vertex {
    /// The point: Web Mercator world units east and south of the track's first
    /// point, then meters of altitude.
    pub(crate) current: [f32; 3],
    pub(crate) previous: [f32; 3],
    pub(crate) next: [f32; 3],
    pub(crate) color: [u8; 4],
    pub(crate) side: f32,
    pub(crate) fraction: f32,
    /// 0 where the segment's other end is `next`, 1 where it is `previous`.
    pub(crate) end: f32,
    /// The colour and the fraction at the segment's other end, which the
    /// shader interpolates toward where it cuts the segment at the near plane.
    pub(crate) partner_color: [u8; 4],
    pub(crate) partner_fraction: f32,
}

pub(crate) const VERTEX_ATTRIBUTES: [(&str, AttributeFormat, usize); 9] = [
    (
        "current",
        AttributeFormat::Float3,
        offset_of!(Vertex, current),
    ),
    (
        "previous",
        AttributeFormat::Float3,
        offset_of!(Vertex, previous),
    ),
    ("next", AttributeFormat::Float3, offset_of!(Vertex, next)),
    (
        "color",
        AttributeFormat::UByte4Normalized,
        offset_of!(Vertex, color),
    ),
    ("side", AttributeFormat::Float, offset_of!(Vertex, side)),
    (
        "fraction",
        AttributeFormat::Float,
        offset_of!(Vertex, fraction),
    ),
    ("end", AttributeFormat::Float, offset_of!(Vertex, end)),
    (
        "partner_color",
        AttributeFormat::UByte4Normalized,
        offset_of!(Vertex, partner_color),
    ),
    (
        "partner_fraction",
        AttributeFormat::Float,
        offset_of!(Vertex, partner_fraction),
    ),
];

/// What one draw of the line takes: where its first point is in the draw's
/// tile, and how the frame and the properties size it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct TrackDraw {
    /// The track's first point, in the units of the draw's tile.
    pub(crate) origin: [f32; 2],
    /// The frame's size, in device pixels.
    pub(crate) viewport: [f32; 2],
    /// The tile units of one world unit, which the vertices' offsets are in.
    pub(crate) scale: f32,
    pub(crate) altitude_scale: f32,
    /// Half the line's width, in device pixels.
    pub(crate) half_width: f32,
    /// The fraction of the line's length that is flown.
    pub(crate) progress: f32,
    /// The factor of the alpha of the line past the progress.
    pub(crate) unflown_opacity: f32,
    pub(crate) pad: [f32; 3],
}

/// What the line's properties say about its look, as they were set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TrackStyle {
    /// The line's width, in CSS pixels.
    pub(crate) width: f32,
    pub(crate) altitude_scale: f32,
    pub(crate) progress: f32,
    pub(crate) unflown_opacity: f32,
}

impl TrackDraw {
    /// A draw of the line from `anchor`, on a frame of `viewport` device
    /// pixels at `pixel_ratio`. The progress and the opacity are fractions, and
    /// a width is not negative.
    pub(crate) fn new(
        anchor: &Anchor,
        style: TrackStyle,
        pixel_ratio: f32,
        viewport: [f32; 2],
    ) -> Self {
        Self {
            origin: anchor.origin,
            viewport,
            scale: anchor.scale,
            altitude_scale: style.altitude_scale,
            half_width: style.width.max(0.0) * pixel_ratio / 2.0,
            progress: style.progress.clamp(0.0, 1.0),
            unflown_opacity: style.unflown_opacity.clamp(0.0, 1.0),
            pad: [0.0; 3],
        }
    }
}

pub(crate) fn create_program(host: &Host<'_>) -> Result<Program> {
    let members = [
        BlockMember::new(
            "origin",
            BlockMemberType::Vec2,
            offset_of!(TrackDraw, origin) as u32,
        ),
        BlockMember::new(
            "viewport",
            BlockMemberType::Vec2,
            offset_of!(TrackDraw, viewport) as u32,
        ),
        BlockMember::new(
            "scale",
            BlockMemberType::Float,
            offset_of!(TrackDraw, scale) as u32,
        ),
        BlockMember::new(
            "altitude_scale",
            BlockMemberType::Float,
            offset_of!(TrackDraw, altitude_scale) as u32,
        ),
        BlockMember::new(
            "half_width",
            BlockMemberType::Float,
            offset_of!(TrackDraw, half_width) as u32,
        ),
        BlockMember::new(
            "progress",
            BlockMemberType::Float,
            offset_of!(TrackDraw, progress) as u32,
        ),
        BlockMember::new(
            "unflown_opacity",
            BlockMemberType::Float,
            offset_of!(TrackDraw, unflown_opacity) as u32,
        ),
        BlockMember::new(
            "pad0",
            BlockMemberType::Float,
            offset_of!(TrackDraw, pad) as u32,
        ),
        BlockMember::new(
            "pad1",
            BlockMemberType::Float,
            offset_of!(TrackDraw, pad) as u32 + 4,
        ),
        BlockMember::new(
            "pad2",
            BlockMemberType::Float,
            offset_of!(TrackDraw, pad) as u32 + 8,
        ),
    ];
    let buffers = [BufferDesc {
        name: "drawableVector",
        kind: BufferKind::Storage,
        slot: 0,
        stages: ShaderStages::Vertex,
        variants: Variants::All,
        block: Some(BlockDesc {
            name: "TrackDraw",
            byte_size: size_of::<TrackDraw>() as u32,
            members: &members,
        }),
        storage_stride: DRAW_STRIDE,
    }];
    let attributes = VERTEX_ATTRIBUTES.map(|(name, format, _)| AttributeDesc::new(name, format));

    let prelude = format!("{}{}", wgsl::COMMON, wgsl::LINE_PRELUDE);
    host.create_program(&ProgramDesc {
        name: "TrackShader",
        buffers: &buffers,
        paint_params: None,
        projection: ProjectionMode::PerDraw,
        attributes: &attributes,
        instance_attributes: &[],
        textures: &[],
        properties: &[],
        wgsl: Some(WgslSource {
            vertex: wgsl::LINE_VERTEX,
            fragment: wgsl::LINE_FRAGMENT,
            prelude: &prelude,
        }),
        msl: None,
        glsl: None,
        glsl_es: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const STYLE: TrackStyle = TrackStyle {
        width: 3.0,
        altitude_scale: 1.0,
        progress: 0.5,
        unflown_opacity: 0.4,
    };

    fn draw(style: TrackStyle) -> TrackDraw {
        TrackDraw::new(&Anchor::new(3, [0.5, 0.5]), style, 2.0, [100.0, 50.0])
    }

    #[test]
    fn the_width_is_css_pixels_times_the_pixel_ratio_and_half_of_it_is_the_reach() {
        assert_eq!(3.0, draw(STYLE).half_width);
    }

    #[test]
    fn the_progress_and_the_unflown_opacity_stay_fractions() {
        for (value, expected) in [(-1.0, 0.0), (0.25, 0.25), (7.0, 1.0)] {
            let draw = draw(TrackStyle {
                progress: value,
                unflown_opacity: value,
                ..STYLE
            });
            assert_eq!((expected, expected), (draw.progress, draw.unflown_opacity));
        }
    }

    #[test]
    fn a_negative_width_draws_a_line_without_width() {
        let draw = draw(TrackStyle {
            width: -4.0,
            ..STYLE
        });
        assert_eq!(0.0, draw.half_width);
    }

    #[test]
    fn the_draw_block_fits_the_stride_of_the_draw_buffer() {
        assert!(size_of::<TrackDraw>() <= DRAW_STRIDE as usize);
    }
}
