//! The way of this computer's own pictures into the library. A camera's goes through what the person chose to stand
//! behind them, and what comes out of it is all there is: the others and the person themselves see the same.

use libwebrtc::{
    video_frame::{I420Buffer, VideoFrame, VideoRotation},
    video_source::native::NativeVideoSource,
};
use ows_backdrop::{Canvas, Effects, Plane, Stage};
use std::sync::Arc;

pub struct Way {
    source: NativeVideoSource,
    /// Nothing for a screen.
    stage: Option<Stage>,
}

/// Light, blue and red, each with the length of its rows. One value of a colour is for four points.
pub type Planes<'a> = [(&'a mut [u8], u32); 3];

impl Way {
    pub fn screen(source: NativeVideoSource) -> Self {
        Self {
            source,
            stage: None,
        }
    }
    pub fn camera(source: NativeVideoSource, effects: &Effects) -> Self {
        let to = source.clone();
        let outlet = move |(width, height): (usize, usize), draw: &mut dyn FnMut(Canvas)| {
            hand(&to, (width as u32, height as u32), |planes| {
                draw(planes.map(|(points, stride)| Plane {
                    points,
                    stride: stride as usize,
                }));
            });
        };
        Self {
            source,
            stage: Some(Stage::new(effects.clone(), Arc::new(outlet))),
        }
    }

    /// Takes a picture whose own planes `fill` writes. The last of an odd number of points is left out.
    pub fn take(&self, (width, height): (u32, u32), fill: impl FnOnce(Planes)) {
        let size = (width & !1, height & !1);
        if size.0 == 0 || size.1 == 0 {
            return;
        }
        // Asked once for each picture: one that goes through an effect never goes past it as well.
        match &self.stage {
            Some(stage) if stage.on() => {
                stage.put((size.0 as usize, size.1 as usize), |canvas| {
                    fill(canvas.map(|plane| (plane.points, plane.stride as u32)));
                });
            }
            _ => hand(&self.source, size, fill),
        }
    }
}

/// Always these three planes: the crate takes a frame of any other kind for one it cannot be, and ends the program, as
/// soon as somebody looks at their own picture.
fn hand(source: &NativeVideoSource, (width, height): (u32, u32), fill: impl FnOnce(Planes)) {
    let mut buffer = I420Buffer::new(width, height);
    let (light, blue, red) = buffer.strides();
    let (y, u, v) = buffer.data_mut();
    fill([(y, light), (u, blue), (v, red)]);
    source.capture_frame(&VideoFrame::new(VideoRotation::VideoRotation0, buffer));
}
