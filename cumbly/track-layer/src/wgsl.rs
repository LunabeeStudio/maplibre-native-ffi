//! The WGSL of the line's and the glider's programs.

/// What both programs start with.
pub(crate) const COMMON: &str = r"
// Whether a point in clip space is in front of the near plane.
fn in_front(clip: vec4<f32>) -> bool {
    return clip.z >= 0.0 && clip.w > 0.0;
}
";

pub(crate) const LINE_VERTEX: &str = r"
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    // -1 and 1 at the line's two edges.
    @location(1) side: f32,
    @location(2) fraction: f32,
    @location(3) @interpolate(flat) progress: f32,
    @location(4) @interpolate(flat) unflown_opacity: f32,
};

// Where a point of the track is in clip space.
fn track_clip(point: vec3<f32>, draw: TrackDraw, projection: ProjectionUBO) -> vec4<f32> {
    let tile_position = draw.origin + point.xy * draw.scale;
    return projectTileWithElevation(tile_position, point.z * draw.altitude_scale, projection);
}

// How far along the segment from `behind`, which the near plane clips, to `front` the plane crosses it.
fn near_plane_fraction(behind: vec4<f32>, front: vec4<f32>) -> f32 {
    return clamp(-behind.z / (front.z - behind.z), 0.0, 1.0);
}

// The point where the segment from `behind` to `front` crosses the plane.
fn at_near_plane(behind: vec4<f32>, front: vec4<f32>) -> vec4<f32> {
    let crossing = mix(behind, front, near_plane_fraction(behind, front));
    return vec4<f32>(crossing.xy, 0.0, crossing.w);
}

fn on_screen(clip: vec4<f32>, half_viewport: vec2<f32>) -> vec2<f32> {
    return clip.xy / clip.w * half_viewport;
}

@vertex
fn main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    let draw = drawableVector[globalIndex.value];
    let projection = projectionVector[globalIndex.value];
    let half_viewport = draw.viewport * 0.5;

    var current = track_clip(in.current, draw, projection);
    var previous = track_clip(in.previous, draw, projection);
    var next = track_clip(in.next, draw, projection);
    var color = vec4<f32>(in.color);
    var fraction = in.fraction;

    // A vertex is one end of one segment: `partner` is the other end, `outer` the neighbour beyond this end.
    var partner = next;
    var outer = previous;
    if (in.end > 0.5) {
        partner = previous;
        outer = next;
    }

    if (!in_front(current)) {
        if (!in_front(partner)) {
            // A segment with both ends behind the camera draws nothing.
            out.position = vec4<f32>(0.0, 0.0, -1.0e9, 1.0);
            out.color = in.color;
            out.side = 0.0;
            out.fraction = 0.0;
            out.progress = 0.0;
            out.unflown_opacity = 0.0;
            return out;
        }
        // The cut end takes the colour and the fraction at the crossing, and butts: the join with the next segment
        // is behind the plane.
        let cut = near_plane_fraction(current, partner);
        color = mix(color, vec4<f32>(in.partner_color), cut);
        fraction = mix(fraction, in.partner_fraction, cut);
        current = at_near_plane(current, partner);
        outer = current;
    }
    if (!in_front(partner)) {
        partner = at_near_plane(partner, current);
    }
    if (!in_front(outer)) {
        outer = at_near_plane(outer, current);
    }
    if (in.end > 0.5) {
        previous = partner;
        next = outer;
    } else {
        previous = outer;
        next = partner;
    }

    let here = on_screen(current, half_viewport);
    let incoming = here - on_screen(previous, half_viewport);
    let outgoing = on_screen(next, half_viewport) - here;
    let incoming_length = length(incoming);
    let outgoing_length = length(outgoing);
    var tangent_in = vec2<f32>(1.0, 0.0);
    if (incoming_length > 0.0001) {
        tangent_in = incoming / incoming_length;
    } else if (outgoing_length > 0.0001) {
        tangent_in = outgoing / outgoing_length;
    }
    var tangent_out = tangent_in;
    if (outgoing_length > 0.0001) {
        tangent_out = outgoing / outgoing_length;
    }

    // The join's mitre, which gets no longer than 2.5 half widths.
    var tangent = tangent_out;
    let bisector = tangent_in + tangent_out;
    if (length(bisector) > 0.0001) {
        tangent = normalize(bisector);
    }
    let mitre = vec2<f32>(-tangent.y, tangent.x);
    let normal = vec2<f32>(-tangent_out.y, tangent_out.x);
    let mitre_scale = 1.0 / max(dot(mitre, normal), MITRE_FLOOR);

    let offset = mitre * (in.side * draw.half_width * mitre_scale) / half_viewport;
    out.position = vec4<f32>(current.xy + offset * current.w, current.z, current.w);
    out.color = color;
    out.side = in.side;
    out.fraction = fraction;
    out.progress = draw.progress;
    out.unflown_opacity = draw.unflown_opacity;
    return out;
}
";

pub(crate) const LINE_FRAGMENT: &str = r"
struct FragmentInput {
    @location(0) color: vec4<f32>,
    @location(1) side: f32,
    @location(2) fraction: f32,
    @location(3) @interpolate(flat) progress: f32,
    @location(4) @interpolate(flat) unflown_opacity: f32,
};

@fragment
fn main(in: FragmentInput) -> @location(0) vec4<f32> {
    let edge = abs(in.side);
    let feather = max(fwidth(in.side) * 1.5, 0.0001);
    let coverage = 1.0 - smoothstep(1.0 - feather, 1.0, edge);
    // The line is lit as a tube: brightest across its middle, with a highlight on its upper side.
    let facing = sqrt(max(1.0 - edge * edge, 0.0));
    let light = 0.55 + 0.45 * facing + 0.18 * pow(max(facing - 0.6 * in.side, 0.0), 6.0);
    let shaded = min(in.color.rgb * light, vec3<f32>(1.0));
    let flown = select(in.unflown_opacity, 1.0, in.fraction <= in.progress);
    return vec4<f32>(shaded, 1.0) * (in.color.a * coverage * flown);
}
";

pub(crate) const LINE_PRELUDE: &str = r"
// The shortest a join's mitre gets, as a fraction of the line's half width, which caps its length at 2.5 half widths.
const MITRE_FLOOR: f32 = 0.4;
";

pub(crate) const GLIDER_VERTEX: &str = r"
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    // Where the fragment is from the disc's center, in device pixels.
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) fill_radius: f32,
    @location(2) @interpolate(flat) outer_radius: f32,
    @location(3) @interpolate(flat) fill: vec4<f32>,
    @location(4) @interpolate(flat) outline: vec4<f32>,
};

@vertex
fn main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    let draw = drawableVector[globalIndex.value];
    let projection = projectionVector[globalIndex.value];
    let center = projectTileWithElevation(draw.origin, draw.altitude, projection);
    out.fill_radius = draw.fill_radius;
    out.outer_radius = draw.outer_radius;
    out.fill = draw.fill;
    out.outline = draw.outline;
    if (!in_front(center)) {
        out.position = vec4<f32>(0.0, 0.0, -1.0e9, 1.0);
        out.local = vec2<f32>(0.0);
        return out;
    }
    // The quad reaches one pixel past the disc, which the fragments fade out.
    out.local = vec2<f32>(in.corner) * (draw.outer_radius + 1.0);
    let offset = out.local / (draw.viewport * 0.5);
    out.position = vec4<f32>(center.xy + offset * center.w, center.z, center.w);
    return out;
}
";

pub(crate) const GLIDER_FRAGMENT: &str = r"
struct FragmentInput {
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) fill_radius: f32,
    @location(2) @interpolate(flat) outer_radius: f32,
    @location(3) @interpolate(flat) fill: vec4<f32>,
    @location(4) @interpolate(flat) outline: vec4<f32>,
};

@fragment
fn main(in: FragmentInput) -> @location(0) vec4<f32> {
    let distance = length(in.local);
    let inside = clamp(in.outer_radius + 0.5 - distance, 0.0, 1.0);
    let filled = clamp(in.fill_radius + 0.5 - distance, 0.0, 1.0) * step(0.0001, in.fill_radius);
    return mix(in.outline, in.fill, filled) * inside;
}
";
