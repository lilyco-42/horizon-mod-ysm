use super::deform;
use super::{Asset, Avatar, Bridge, Live, Skin, player_state};
use crate::ytree_engine::{Grip, SampleTime, YTreeModel, retarget::Binding};
use glam::{Affine3A, Mat4, Vec3};

#[derive(Default)]
pub(super) struct Playback {
    pub borrowed: bool,
    pub native: Option<String>,
    pub current: String,
    pub clock: Clock,
}

#[derive(Default)]
pub(super) struct Clock {
    start: Option<f64>,
    pub elapsed: f64,
}

impl Playback {
    fn tick(&mut self, name: &str, time: f64) -> f64 {
        if self.current != name || self.clock.start.is_none_or(|s| s > time) {
            self.current.clear();
            self.current.push_str(name);
            self.clock.start = Some(time);
        }
        self.clock.elapsed = time - self.clock.start.unwrap_or(time);
        self.clock.elapsed
    }
}

impl Skin {
    pub fn new(asset: &Asset) -> Self {
        Self {
            palette: vec![None; asset.joints.len()],
            pose: vec![Affine3A::IDENTITY; asset.joints.len()],
            points: vec![[0.; 3]; asset.mesh.vertices.len()],
        }
    }
    pub(super) fn deform(&mut self, asset: &Asset, pct: f32) {
        let s = asset.mesh.scale * pct;
        deform::prepare(&self.pose, &mut self.palette);
        for (out, vertex) in self.points.iter_mut().zip(&asset.mesh.vertices) {
            let p = deform::point(vertex, &self.pose, &self.palette);
            *out = [p.x * s, (p.z - asset.mesh.floor) * s, -p.y * s];
        }
    }

    /// Grounding is a final world-space correction, never fed into the next frame.
    /// Preserve authored flight, jumping and the airborne part of a running stride.
    pub(super) fn contact(&mut self, motion: &str, scale: f32) -> f32 {
        let name = motion.rsplit(':').next().unwrap_or(motion);
        let walking = matches!(name, "walk" | "sneak" | "sneaking");
        let resting = matches!(name, "sleep" | "sit");
        let standing = name == "idle" || name.starts_with("extra");
        if !(walking || standing || resting || matches!(name, "run" | "swim" | "swim_stand")) {
            return 0.;
        }
        let floor = self
            .points
            .iter()
            .map(|p| p[1])
            .fold(f32::INFINITY, f32::min);
        let lift = if resting {
            -floor
        } else if walking {
            -floor.min(0.04 * scale)
        } else if standing && floor < -0.08 * scale {
            // A deliberate floor-relative gesture, not a small proportion mismatch.
            0.
        } else {
            (-floor).max(0.)
        };
        if lift.abs() > 1e-6 {
            for v in &mut self.points {
                v[1] += lift;
            }
        }
        lift
    }

    pub fn grips(&self, asset: &Asset, live: Option<&Binding>, pct: f32) -> [Option<Grip>; 2] {
        let scale = asset.mesh.scale * pct;
        asset.sockets.map(|id| {
            let i = id?;
            if live.is_some_and(|b| b.hidden(i)) {
                return None;
            }
            let t = self.pose[i];
            let p = t.transform_point3(Vec3::from(asset.joints[i].pivot));
            let pos = [p.x * scale, (p.z - asset.mesh.floor) * scale, -p.y * scale];
            let r = Mat4::from(t).to_cols_array_2d();
            let axes = [0, 2, 1, 3];
            Some((3, pos, axes.map(|col| axes.map(|row| r[col][row]))))
        })
    }
}

impl Avatar {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let asset = Asset::parse(bytes)?;
        let skin = Skin::new(&asset);
        Some(Self {
            asset,
            skin,
            bridge: None,
            play: Playback::default(),
        })
    }

    pub fn bind(&mut self, source: &'static YTreeModel) {
        if self
            .bridge
            .as_ref()
            .is_some_and(|b| std::ptr::eq(b.source, source))
        {
            return;
        }
        let binding = Binding::new(source, &self.asset.joints);
        self.bridge = Some(Bridge { source, binding });
        self.play.clock.start = None;
    }

    fn native(&mut self, state: &str, time: f64) {
        let key = self.play.native.as_deref().unwrap_or(state);
        if let Some((name, clip)) = self
            .asset
            .clips
            .get_key_value(key)
            .or_else(|| self.asset.clips.get_key_value("idle"))
        {
            let elapsed = self.play.tick(name, time);
            clip.sample(elapsed, &self.asset.joints, &mut self.skin.pose);
        } else {
            self.play.tick("rest", time);
            self.skin.pose.fill(Affine3A::IDENTITY);
        }
    }

    fn borrowed(&mut self, live: Live<'_>, time: f64) -> Option<&'static str> {
        let source = live.source?;
        self.bind(source);
        let b = &mut self.bridge.as_mut()?.binding;
        let state = if let Some(id) = live.named {
            let name = source.animation_name(id)?;
            let elapsed = self.play.tick(name, time);
            b.named(source, id, elapsed as f32)?;
            "custom"
        } else {
            let frame = live.frame;
            let basic = player_state(frame.st);
            // A missing base clip must not suppress a native clip on legacy rigs.
            // Keep the shared YSM sampler for item use, gaze and layered actions.
            if frame.water().is_none()
                && frame.gesture == 0
                && frame.items == [None, None]
                && !frame.st.main_swinging
                && !frame.st.off_swinging
                && frame.player.death_time == 0
                && frame.player.hurt_time == 0
                && self.asset.clips.contains_key(basic)
                && !b.has_base(basic)
            {
                return None;
            }
            let water_elapsed = frame
                .water()
                .map(|action| self.play.tick(action.name(), time) as f32);
            let state = b.automatic(
                source,
                frame,
                SampleTime {
                    now: time,
                    water_elapsed,
                },
            );
            self.play.tick(state, time);
            state
        };
        b.solve(source, &self.asset.joints, &mut self.skin.pose)
            .then_some(state)
    }

    pub fn sample(&mut self, live: Live<'_>, time: f64, pct: f32) -> (&'static str, bool) {
        let time = if time.is_finite() { time } else { 0. };
        let borrowed = if self.play.native.is_none() {
            self.borrowed(live, time)
        } else {
            None
        };
        let label = borrowed.unwrap_or_else(|| {
            let basic = player_state(live.frame.st);
            self.native(basic, time);
            if self.play.native.is_some() {
                "custom"
            } else {
                basic
            }
        });
        self.play.borrowed = borrowed.is_some();
        self.skin.deform(&self.asset, pct);
        if borrowed.is_some()
            && (live.frame.player.on_ground || label == "sleep" || live.named.is_some())
        {
            let lift = self.skin.contact(&self.play.current, pct);
            // Include the same offset in socket space so held items stay attached.
            for t in &mut self.skin.pose {
                t.translation.z += lift / (self.asset.mesh.scale * pct);
            }
        }
        (label, borrowed.is_some())
    }
}
