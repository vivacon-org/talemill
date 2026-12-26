//! The camera of the 2D stage as a real one. It looks straight ahead from the height of a toy's
//! chest, and its picture is shifted like that of an old wooden camera: walls stay upright, and
//! everything on the plane z = 0 lies on the screen exactly where the 2D engine expects it, so
//! speech bubbles and captions fit.
use crate::gpu::View;
use studio_domain::storyboard::Aspect;

/// Height of the eye over the floor.
const EYE: f32 = 2.35;

/// The camera of the 2D stage: a point on the stage, how much larger, a shake.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub zoom: f32,
    pub x: f32,
    pub y: f32,
    pub dx: f32,
    pub dy: f32,
    pub rot: f32,
}

/// Width and height of the stage, the line of the ground, and the point of the screen the camera turns around.
pub fn screen(aspect: Aspect) -> (f32, f32, f32, (f32, f32)) {
    let (w, h) = aspect.size();
    let (w, h) = (w as f32, h as f32);
    let ground = if aspect == Aspect::Tall { 1290.0 } else { 900.0 };
    (w, h, ground, (w / 2.0, h * if aspect == Aspect::Tall { 0.43 } else { 0.5 }))
}
/// Where the camera of the stage rests.
pub fn home(aspect: Aspect) -> Shot {
    let (_, _, ground, (_, cy)) = screen(aspect);
    Shot { zoom: 1.0, x: 0.0, y: cy - ground, dx: 0.0, dy: 0.0, rot: 0.0 }
}

/// Fills in the places of the camera.
pub fn aim(view: &mut View, aspect: Aspect, s: &Shot, now: f32) {
    let (_, h, _, (cx, cy)) = screen(aspect);
    let far = if aspect == Aspect::Tall { 25.0 } else { 21.0 };
    // going closer instead of cutting out a part: things in front and behind move against each other
    let z = far / s.zoom.max(0.2).powf(0.8);
    let up = (-(s.y - home(aspect).y) / 100.0 * 0.4 * (s.zoom - 0.6).clamp(0.0, 1.0)).clamp(-1.2, 3.0);
    view.eye = [s.x / 100.0 * 0.9, EYE + up, z, now];
    let unit = 0.01 / s.zoom;
    let corner = (s.x / 100.0 - (cx + s.dx) * unit, -s.y / 100.0 + (cy + s.dy) * unit);
    view.plane = [corner.0, corner.1, h * unit, EYE];
    let a = s.rot.to_radians();
    view.roll = [a.cos(), a.sin(), s.x / 100.0, -s.y / 100.0];
}

/// Where a point of the room lies on the stage of 1080 x 1920 or 1920 x 1080.
pub fn seen_at(view: &View, aspect: Aspect, p: glam::Vec3) -> (f32, f32) {
    let (_, h, _, _) = screen(aspect);
    let eye = glam::Vec3::new(view.eye[0], view.eye[1], view.eye[2]);
    let k = eye.z / (eye.z - p.z).max(0.5);
    let on = eye + (p - eye) * k;
    let unit = view.plane[2] / h;
    ((on.x - view.plane[0]) / unit, (view.plane[1] - on.y) / unit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec3;

    #[test]
    fn the_stage_lies_where_the_2d_engine_expects_it() {
        for aspect in [Aspect::Tall, Aspect::Wide] {
            let (w, _, ground, (cx, cy)) = screen(aspect);
            let mut v = View::default();
            aim(&mut v, aspect, &home(aspect), 0.0);
            let (x, y) = seen_at(&v, aspect, vec3(0.0, 0.0, 0.0));
            assert!((x - w / 2.0).abs() < 0.1 && (y - ground).abs() < 0.1, "{x} {y}");
            // a zoom to a face keeps the face in the middle
            let s = Shot { zoom: 1.4, x: -290.0, y: -330.0, ..home(aspect) };
            aim(&mut v, aspect, &s, 0.0);
            let (x, y) = seen_at(&v, aspect, vec3(-2.9, 3.3, 0.0));
            assert!((x - cx).abs() < 0.1 && (y - cy).abs() < 0.1, "{x} {y}");
        }
    }
}
