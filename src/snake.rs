use std::path::Path as FsPath;

use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform,
};

use crate::pet::RenderStyle;

const SE: f32 = 0.374_606_6; // sin(22°)
const CE: f32 = 0.927_183_87; // cos(22°)

pub const SNAKE_NODES: usize = 7;

// Unstuffed crisp yellow/purple hollow fabric palette (exact photo match).
const YELLOW_BASE: (u8, u8, u8) = (0xE6, 0xC6, 0x3B);
const YELLOW_LIT: (u8, u8, u8) = (0xF4, 0xE0, 0x70);
const YELLOW_SHADE: (u8, u8, u8) = (0xC0, 0x9B, 0x1F);
const PURPLE_BASE: (u8, u8, u8) = (0x79, 0x44, 0xC6);
const PURPLE_LIT: (u8, u8, u8) = (0x96, 0x66, 0xDE);
const PURPLE_SHADE: (u8, u8, u8) = (0x54, 0x29, 0x96);
const CAVITY_DARK: (u8, u8, u8) = (0x12, 0x10, 0x1A);
const TONGUE_RED: (u8, u8, u8) = (0xDE, 0x2B, 0x3A);
const TONGUE_SHADE: (u8, u8, u8) = (0xAD, 0x1C, 0x28);
const EYE_BLACK: (u8, u8, u8) = (0x1B, 0x1B, 0x1F);
const INK_DARK: (u8, u8, u8) = (0x2F, 0x34, 0x3D);
const STICKER_WHITE: (u8, u8, u8) = (0xFF, 0xFF, 0xFF);

// Rest segment lengths (unscaled local units):
// 0=head, 1..=4=4 hollow diamond pods, 5=flat rear seam, 6=flat yellow webbing loop end.
const SEG_LEN_BASE: [f32; SNAKE_NODES - 1] = [20.5, 22.0, 22.0, 21.5, 19.5, 24.5];

#[derive(Clone, Copy, Debug)]
pub struct SnakeNode {
    pub x: f32,
    pub z: f32,
    pub y: f32,
    pub px: f32,
    pub pz: f32,
    pub py: f32,
}

impl SnakeNode {
    const fn new(x: f32, z: f32, y: f32) -> Self {
        Self { x, z, y, px: x, pz: z, py: y }
    }

    #[inline]
    fn screen(self) -> (f32, f32) {
        (self.x, self.z * SE - self.y * CE)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SnakeStepInfo {
    pub pull_dx: f32,
    pub pull_dz: f32,
    pub stretch_px: f32,
    pub head_x: f32,
    pub head_depth_y: f32,
    pub head_y: f32,
}

/// 2.5D articulated Verlet chain representing the unstuffed, hollow, crisp-fabric
/// yellow/purple 4-pod pinched-diamond treat snake toy for Pepper.
pub struct SnakeToy {
    pub nodes: [SnakeNode; SNAKE_NODES],
    pub bounds: (f32, f32, f32, f32), // x0, x1, z0, z1
    pub scale: f32,
    pub seg_lens: [f32; SNAKE_NODES - 1],
    placed: bool,
    z_plane: f32,
    tug_vib_t: f32,
    carry_side: f32,
    carry_wave_t: f32,
    was_mouth_carry: bool,
}

impl SnakeToy {
    pub fn new(work_left: f32, work_top: f32, work_w: f32, work_h: f32, scale: f32) -> Self {
        let mut s = Self {
            nodes: [SnakeNode::new(0.0, 0.0, 0.0); SNAKE_NODES],
            bounds: (0.0, 1.0, 0.0, 1.0),
            scale,
            seg_lens: SEG_LEN_BASE.map(|v| v * scale),
            placed: false,
            z_plane: 0.0,
            tug_vib_t: 0.0,
            carry_side: 1.0,
            carry_wave_t: 0.0,
            was_mouth_carry: false,
        };
        s.set_bounds(work_left, work_top, work_w, work_h, scale, true);
        s
    }

    pub fn rest_total_len(&self) -> f32 {
        self.seg_lens.iter().sum()
    }

    pub fn set_bounds(
        &mut self,
        left: f32,
        top: f32,
        width: f32,
        height: f32,
        scale: f32,
        reset: bool,
    ) {
        self.scale = scale;
        self.seg_lens = SEG_LEN_BASE.map(|v| v * scale);
        if reset {
            self.placed = false;
        }
        let pad = 22.0 * scale;
        self.bounds = (
            left + pad,
            (left + width - pad).max(left + pad + 10.0),
            (top + pad * 1.4) / SE,
            (top + height - pad * 0.8) / SE,
        );
        if !self.placed {
            self.placed = true;
            // Start in a crisp articulated S-curve resting on the desktop left of the ball.
            let hx = left + width * 0.56;
            let hz = (top + height * 0.74) / SE;
            self.z_plane = hz;
            let offsets: [(f32, f32); SNAKE_NODES] = [
                (0.0, 0.0),
                (1.0, 0.25),
                (2.0, -0.18),
                (3.0, 0.20),
                (4.0, -0.12),
                (4.92, 0.06),
                (6.05, 0.14),
            ];
            let mut x = hx;
            let mut z = hz;
            self.nodes[0] = SnakeNode::new(x, z, 0.0);
            for i in 1..SNAKE_NODES {
                let d_prev = offsets[i - 1];
                let d_cur = offsets[i];
                let dx = d_cur.0 - d_prev.0;
                let dz = (d_cur.1 - d_prev.1) * 1.9;
                let dl = dx.hypot(dz * SE).max(1e-4);
                let seg = self.seg_lens[i - 1];
                x += dx / dl * seg;
                z += dz / dl * seg;
                self.nodes[i] = SnakeNode::new(x, z, 0.0);
            }
        }
        for n in &mut self.nodes {
            n.x = n.x.clamp(self.bounds.0, self.bounds.1);
            n.z = n.z.clamp(self.bounds.2, self.bounds.3);
            n.px = n.x;
            n.pz = n.z;
        }
    }

    #[inline]
    pub fn head_world(&self) -> (f32, f32, f32) {
        let h = self.nodes[0];
        (h.x, h.z * SE, h.y)
    }

    /// Screen center of the floating overlay window (midpoint of the chain).
    pub fn window_center_screen(&self) -> (f32, f32) {
        let mut sx = 0.0f32;
        let mut sy = 0.0f32;
        for n in &self.nodes {
            let (nx, ny) = n.screen();
            sx += nx;
            sy += ny;
        }
        let inv = 1.0 / SNAKE_NODES as f32;
        (sx * inv, sy * inv)
    }

    /// Ground depth Y used for Z-sorting against the pet and ball windows.
    pub fn depth_y(&self) -> f32 {
        let mut z_max = self.nodes[0].z;
        for n in &self.nodes[1..] {
            z_max = z_max.max(n.z);
        }
        z_max * SE
    }

    pub fn begin_grab(&mut self, ref_depth_y: f32) {
        self.z_plane = (ref_depth_y / SE).clamp(self.bounds.2, self.bounds.3);
    }

    /// Launch the hollow snake with a crisp whip arc when flung and released by the user.
    pub fn fling(&mut self, vx: f32, vz: f32, vy: f32, dt: f32) {
        let dt = dt.clamp(0.008, 0.025);
        for (i, n) in self.nodes.iter_mut().enumerate() {
            let t = i as f32 / (SNAKE_NODES - 1) as f32;
            let w = 0.88 + 0.16 * t;
            let wy = 0.92 + 0.12 * t;
            n.y = n.y.max(10.0 * self.scale);
            n.px = n.x - vx * w * dt;
            n.pz = n.z - vz * w * dt;
            n.py = n.y - vy * wy * dt;
        }
    }

    /// Hit-test against all 7 nodes and connecting pod segments.
    pub fn hit_test(&self, sx: f32, sy: f32) -> bool {
        let hit_r = 16.5 * self.scale;
        for i in 0..SNAKE_NODES {
            let (ax, ay) = self.nodes[i].screen();
            if (sx - ax).hypot(sy - ay) <= hit_r {
                return true;
            }
            if i + 1 < SNAKE_NODES {
                let (bx, by) = self.nodes[i + 1].screen();
                if dist_to_segment(sx, sy, ax, ay, bx, by) <= hit_r {
                    return true;
                }
            }
        }
        false
    }

    /// Advance 2.5D articulated Verlet physics.
    /// - `mouse_hold`: `Some((mouse_x, mouse_screen_y, ref_depth_y))` when user holds the tail loop.
    /// - `mouth_hold`: `Some((bite_x, bite_depth_y, bite_height_y))` when Pepper has the head latched.
    pub fn step(
        &mut self,
        dt: f32,
        mouse_hold: Option<(f32, f32, f32)>,
        mouth_hold: Option<(f32, f32, f32)>,
    ) -> SnakeStepInfo {
        let dt = dt.clamp(0.001, 0.033);
        let dt2 = dt * dt;
        const GRAV: f32 = 980.0;
        let max_lift = 175.0 * self.scale;
        let min_dangle_lift = 22.0 * self.scale;
        let rest_len = self.rest_total_len();

        // Determine mouse 3D anchor if held by the tail pull loop.
        let ref_z_opt = mouse_hold.map(|(_, _, rdy)| (rdy / SE).clamp(self.bounds.2, self.bounds.3));
        let mouse_anchor = mouse_hold.map(|(mx, my_scr, ref_depth_y)| {
            let (target_zp, my_lift) = if mouth_hold.is_some() {
                let raw_y = (ref_depth_y - my_scr) / CE;
                if raw_y >= 8.0 * self.scale {
                    (
                        (ref_depth_y / SE).clamp(self.bounds.2, self.bounds.3),
                        raw_y.clamp(8.0 * self.scale, 155.0 * self.scale),
                    )
                } else {
                    let lift = 8.0 * self.scale;
                    (
                        ((my_scr + lift * CE) / SE).clamp(self.bounds.2, self.bounds.3),
                        lift,
                    )
                }
            } else {
                // Keep z_plane anchored near the ground reference unless cursor pulls far above/below.
                let raw_y = (self.z_plane * SE - my_scr) / CE;
                let zp = if raw_y > max_lift {
                    ((my_scr + max_lift * CE) / SE).clamp(self.bounds.2, self.bounds.3)
                } else if raw_y < min_dangle_lift {
                    ((my_scr + min_dangle_lift * CE) / SE).clamp(self.bounds.2, self.bounds.3)
                } else {
                    let blend = 1.0 - (-dt / 0.35).exp();
                    let rzp = (ref_depth_y / SE).clamp(self.bounds.2, self.bounds.3);
                    self.z_plane + (rzp - self.z_plane) * blend
                };
                let lift = ((zp * SE - my_scr) / CE).clamp(min_dangle_lift, max_lift);
                (zp, lift)
            };
            self.z_plane = target_zp;
            let mx_c = mx.clamp(self.bounds.0, self.bounds.1);
            (mx_c, self.z_plane, my_lift)
        });

        let mouth_anchor = mouth_hold.map(|(bx, b_depth_y, by)| {
            (
                bx.clamp(self.bounds.0, self.bounds.1),
                (b_depth_y / SE).clamp(self.bounds.2, self.bounds.3),
                by.clamp(4.0 * self.scale, 140.0 * self.scale),
            )
        });

        // Subtle crisp-fabric taut vibration when actively tugged from both ends.
        let mut stretch_px = 0.0f32;
        let mut pull_dx = 0.0f32;
        let mut pull_dz = 0.0f32;
        if let (Some(ma), Some(ba)) = (mouse_anchor, mouth_anchor) {
            let dx = ma.0 - ba.0;
            let dz = ma.1 - ba.1;
            let dy = ma.2 - ba.2;
            let d3 = (dx * dx + (dz * SE) * (dz * SE) + dy * dy).sqrt();
            stretch_px = (d3 - rest_len).max(0.0);
            // Measure horizontal pull relative to Pepper's ground ref plane so holding straight
            // up above her head doesn't trigger backward-Z snout feedback or sign-flipping.
            let pd_z = ma.1 - ref_z_opt.unwrap_or(ba.1);
            let hpx = dx.hypot(pd_z * SE);
            let dead = ((hpx - 24.0 * self.scale) / (28.0 * self.scale)).clamp(0.0, 1.0);
            if dead > 0.0 {
                let hlen = dx.hypot(pd_z).max(1e-4);
                pull_dx = (dx / hlen) * dead;
                pull_dz = (pd_z / hlen) * dead;
            }
            self.tug_vib_t += dt * 42.0;
        } else {
            self.tug_vib_t = 0.0;
        }

        // Whole-snake sleep state: when unheld and settled flat on the ground, skip
        // Verlet integration & constraint relaxation completely (0.000 px drift).
        let unheld = mouse_anchor.is_none() && mouth_anchor.is_none();
        let prev_mx = self.nodes[0].x;
        let prev_mz = self.nodes[0].z;
        let mouth_only = mouth_anchor.is_some() && mouse_anchor.is_none();
        let mut mouth_bx = 0.0f32;
        let mut mouth_bz = 0.0f32;
        let mut mvz_scr = 0.0f32;
        let mut msp = 0.0f32;
        let mut vert_ratio = 0.0f32;
        if mouth_only {
            if !self.was_mouth_carry {
                let dx_tail = self.nodes[SNAKE_NODES - 1].x - self.nodes[0].x;
                if dx_tail.abs() > 14.0 * self.scale {
                    self.carry_side = dx_tail.signum();
                }
            }
            let (bx, bz, _by) = mouth_anchor.unwrap();
            mouth_bx = bx;
            mouth_bz = bz;
            let mvx = (bx - prev_mx) / dt;
            mvz_scr = ((bz - prev_mz) * SE) / dt;
            msp = mvx.hypot(mvz_scr);
            if msp > 35.0 {
                vert_ratio = (mvz_scr.abs() / msp).powi(2);
                self.carry_wave_t += dt * 11.0;
            }
        }
        self.was_mouth_carry = mouth_only;
        if unheld
            && self.nodes.iter().all(|n| {
                n.y <= 0.5
                    && (n.x - n.px).hypot((n.z - n.pz) * SE) < 0.8 * self.scale
                    && (n.y - n.py).abs() < 0.8 * self.scale
            })
        {
            for n in &mut self.nodes {
                n.y = 0.0;
                n.py = 0.0;
                n.px = n.x;
                n.pz = n.z;
            }
            self.tug_vib_t = 0.0;
            let (hx, hdy, hy) = self.head_world();
            return SnakeStepInfo {
                pull_dx: 0.0,
                pull_dz: 0.0,
                stretch_px: 0.0,
                head_x: hx,
                head_depth_y: hdy,
                head_y: hy,
            };
        }

        // Verlet integration (low damping in air so the light hollow shell swings briskly,
        // firmer damping + Coulomb static friction on the ground so it settles crisply).
        for (i, n) in self.nodes.iter_mut().enumerate() {
            if (i == 0 && mouth_anchor.is_some()) || (i == SNAKE_NODES - 1 && mouse_anchor.is_some())
            {
                continue;
            }
            let damp = if n.y <= 0.6 {
                0.80
            } else if unheld {
                0.985
            } else {
                0.965
            };
            let mut vx = (n.x - n.px) * damp;
            let mut vz = (n.z - n.pz) * damp;
            let vy = (n.y - n.py) * damp;
            if unheld && n.y <= 0.5 && vx.hypot(vz * SE) < 0.65 * self.scale {
                vx = 0.0;
                vz = 0.0;
            }
            n.px = n.x;
            n.pz = n.z;
            n.py = n.y;
            n.x += vx;
            n.z += vz;
            n.y += vy - GRAV * dt2;
            if n.y < 0.0 {
                n.y = 0.0;
                if vy.abs() < 1.2 * self.scale {
                    n.py = 0.0;
                } else {
                    n.py = n.y + vy * 0.14;
                }
                // Ground friction keeps resting pods from sliding endlessly.
                if vx.hypot(vz * SE) < 0.65 * self.scale {
                    n.px = n.x;
                    n.pz = n.z;
                } else {
                    n.px = n.x - vx * 0.65;
                    n.pz = n.z - vz * 0.65;
                }
            }
            // Subtle crisp breeze/sway when dangling by the tail loop.
            if mouse_anchor.is_some() && mouth_anchor.is_none() {
                n.z += (self.z_plane - n.z) * (1.0 - (-dt / 0.18).exp());
            }
            // Natural side-draped carry when Pepper carries the snake in her mouth vertically
            // so it swings playfully off to one side instead of trailing as a stiff vertical stick.
            if mouth_only && i > 0 {
                let fi = i as f32;
                let frac = fi / (SNAKE_NODES - 1) as f32;
                let wave = (self.carry_wave_t - fi * 0.95).sin();
                if vert_ratio > 0.12 {
                    let target_x = mouth_bx + self.carry_side * fi * 16.5 * self.scale;
                    let trail_dir = if mvz_scr >= 0.0 { -1.0 } else { 1.0 };
                    let target_z = mouth_bz + trail_dir * fi * 5.2 * self.scale / SE;
                    let k = 1.0 - (-dt * (6.5 * vert_ratio)).exp();
                    n.x += (target_x - n.x) * k;
                    n.z += (target_z - n.z) * k;
                    n.y = (n.y + wave * 3.2 * self.scale * frac * vert_ratio)
                        .clamp(0.0, 42.0 * self.scale);
                    n.z += wave * (2.6 * self.scale / SE) * frac * vert_ratio;
                }
                if msp > 35.0 {
                    n.z += wave * (1.2 * self.scale / SE) * frac * (1.0 - vert_ratio);
                }
            }
        }

        // Distance constraint relaxation (8 iterations -> nearly inextensible crisp fabric).
        let vib_amp = if stretch_px > 18.0 * self.scale {
            ((stretch_px - 18.0 * self.scale) * 0.025).min(1.4 * self.scale)
        } else {
            0.0
        };
        let tension_scale = if mouse_anchor.is_some() && mouth_anchor.is_some() && stretch_px > 0.0 {
            (rest_len + stretch_px) / rest_len.max(1e-4)
        } else {
            1.0
        };
        for iter in 0..12 {
            if let Some((bx, bz, by)) = mouth_anchor {
                self.nodes[0].x = bx;
                self.nodes[0].z = bz;
                self.nodes[0].y = by;
            }
            if let Some((mx, mz, my)) = mouse_anchor {
                let last = SNAKE_NODES - 1;
                self.nodes[last].x = mx;
                self.nodes[last].z = mz;
                self.nodes[last].y = my;
            }

            // Mild angular stiffness across the hollow diamond joints only when held by the user,
            // weighted by adjacent segment lengths so unequal pods never inject axial drift.
            if mouse_anchor.is_some() {
                for i in 1..SNAKE_NODES - 1 {
                    if (i == 0 && mouth_anchor.is_some())
                        || (i == SNAKE_NODES - 1 && mouse_anchor.is_some())
                    {
                        continue;
                    }
                    let a = self.nodes[i - 1];
                    let c = self.nodes[i + 1];
                    let l0 = self.seg_lens[i - 1];
                    let l1 = self.seg_lens[i];
                    let w = l0 / (l0 + l1).max(1e-4);
                    let mx = a.x + (c.x - a.x) * w;
                    let mz = a.z + (c.z - a.z) * w;
                    let my = a.y + (c.y - a.y) * w;
                    let stiff = if mouse_anchor.is_some() && mouth_anchor.is_some() {
                        0.06
                    } else {
                        0.015
                    };
                    self.nodes[i].x += (mx - self.nodes[i].x) * stiff;
                    self.nodes[i].z += (mz - self.nodes[i].z) * stiff;
                    self.nodes[i].y += (my - self.nodes[i].y) * stiff;
                    if iter == 0 && vib_amp > 0.0 {
                        let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                        self.nodes[i].y += sign * vib_amp * self.tug_vib_t.sin() * 0.35;
                    }
                }
            }

            // Alternate sweep direction each iteration to eliminate Gauss-Seidel directional bias.
            let forward = iter % 2 == 0;
            for k in 0..SNAKE_NODES - 1 {
                let i = if forward { k } else { SNAKE_NODES - 2 - k };
                let target = self.seg_lens[i] * tension_scale;
                let a = self.nodes[i];
                let b = self.nodes[i + 1];
                let dx = b.x - a.x;
                let dz = (b.z - a.z) * SE;
                let dy = b.y - a.y;
                let dist = (dx * dx + dz * dz + dy * dy).sqrt().max(1e-4);
                let diff = (dist - target) / dist;
                let pin_a = i == 0 && mouth_anchor.is_some();
                let pin_b = i + 1 == SNAKE_NODES - 1 && mouse_anchor.is_some();
                match (pin_a, pin_b) {
                    (true, true) => {}
                    (true, false) => {
                        self.nodes[i + 1].x -= dx * diff;
                        self.nodes[i + 1].z -= (dz / SE) * diff;
                        self.nodes[i + 1].y -= dy * diff;
                    }
                    (false, true) => {
                        self.nodes[i].x += dx * diff;
                        self.nodes[i].z += (dz / SE) * diff;
                        self.nodes[i].y += dy * diff;
                    }
                    (false, false) => {
                        let half = diff * 0.5;
                        self.nodes[i].x += dx * half;
                        self.nodes[i].z += (dz / SE) * half;
                        self.nodes[i].y += dy * half;
                        self.nodes[i + 1].x -= dx * half;
                        self.nodes[i + 1].z -= (dz / SE) * half;
                        self.nodes[i + 1].y -= dy * half;
                    }
                }
            }

            for (i, n) in self.nodes.iter_mut().enumerate() {
                if n.y < 0.0 && !(i == 0 && mouth_anchor.is_some()) {
                    n.y = 0.0;
                }
                n.x = n.x.clamp(self.bounds.0, self.bounds.1);
                n.z = n.z.clamp(self.bounds.2, self.bounds.3);
            }
        }

        // Prevent tiny ground constraint corrections from turning into residual Verlet velocity.
        if unheld {
            for n in &mut self.nodes {
                if n.y <= 0.5 && (n.x - n.px).hypot((n.z - n.pz) * SE) < 0.45 * self.scale {
                    n.px = n.x;
                    n.pz = n.z;
                }
            }
        }

        if let Some((bx, bz, by)) = mouth_anchor {
            self.nodes[0].x = bx;
            self.nodes[0].z = bz;
            self.nodes[0].y = by;
            self.nodes[0].px = bx;
            self.nodes[0].pz = bz;
            self.nodes[0].py = by;
        }
        if let Some((mx, mz, my)) = mouse_anchor {
            let last = SNAKE_NODES - 1;
            self.nodes[last].x = mx;
            self.nodes[last].z = mz;
            self.nodes[last].y = my;
            self.nodes[last].px = mx;
            self.nodes[last].pz = mz;
            self.nodes[last].py = my;
        }

        let (hx, hdy, hy) = self.head_world();
        SnakeStepInfo {
            pull_dx,
            pull_dz,
            stretch_px,
            head_x: hx,
            head_depth_y: hdy,
            head_y: hy,
        }
    }

    /// Render the crisp, unstuffed hollow 4-pod yellow/purple snake toy into `pm`.
    /// `(ox, oy)` is the screen coordinate corresponding to pixel `(0, 0)` of `pm`.
    pub fn render_into(
        &self,
        pm: &mut Pixmap,
        ox: f32,
        oy: f32,
        style: RenderStyle,
        hide_tongue_in_mouth: bool,
    ) {
        let s = self.scale;
        let line_art = style == RenderStyle::LineArt;
        let pts: [(f32, f32); SNAKE_NODES] = std::array::from_fn(|i| {
            let (sx, sy) = self.nodes[i].screen();
            (sx - ox, sy - oy)
        });
        let gpts: [(f32, f32); SNAKE_NODES] = std::array::from_fn(|i| {
            let n = self.nodes[i];
            (n.x - ox, n.z * SE - oy)
        });

        // 1. Soft ground shadow ellipses projected straight down to desktop plane y=0.
        for i in 0..SNAKE_NODES - 1 {
            let a = gpts[i];
            let b = gpts[i + 1];
            let h = 0.5 * (self.nodes[i].y + self.nodes[i + 1].y);
            let fade = (1.0 - h / (210.0 * s)).clamp(0.18, 1.0);
            let w = (if i == 0 { 11.5 } else if i == 5 { 5.2 } else { 9.5 }) * s * (1.0 + h / (320.0 * s));
            let mut pb = PathBuilder::new();
            pb.move_to(a.0, a.1 + 1.5 * s);
            pb.line_to(b.0, b.1 + 1.5 * s);
            if let Some(p) = pb.finish() {
                let mut st = Stroke::default();
                st.width = w * 1.45;
                st.line_cap = LineCap::Round;
                pm.stroke_path(&p, &rgba(30, 26, 40, (0.14 * fade * 255.0) as u8), &st, Transform::identity(), None);
            }
        }

        // 2. White sticker die-cut backdrop pass (unifies the whole articulated silhouette).
        let border = 3.2 * s;
        self.draw_silhouette_pass(pm, &pts, s, border, rgb(STICKER_WHITE), hide_tongue_in_mouth);
        if line_art {
            self.draw_silhouette_pass(pm, &pts, s, 1.35 * s, rgb(INK_DARK), hide_tongue_in_mouth);
        }

        // 3. Draw back-to-front: tail pull loop -> 4 pinched-diamond pods (1->2..4->5) -> neck wedge (0->1) -> blunt spade head.
        self.draw_tail_loop(pm, pts[5], pts[6], s, line_art);

        // Compute outward dorsal/upward normal per segment so yellow is always on top
        // and purple on bottom (consistent 50/50 horizontal split matching real toy).
        for i in (1..=4).rev() {
            let prev = pts[i];
            let cur = pts[i + 1];
            let purple_prominent = (i % 2) == 0; // Alternating 90° pinched-diamond facets!
            self.draw_diamond_pod(pm, prev, cur, s, purple_prominent, line_art, i);
        }
        // Tapered neck pinch bridging head (pts[0]) seamlessly into pod 1 (pts[1]).
        self.draw_diamond_pod(pm, pts[0], pts[1], s * 0.92, false, line_art, 0);

        self.draw_head(pm, pts[0], pts[1], s, line_art, hide_tongue_in_mouth);
    }

    fn draw_silhouette_pass(
        &self,
        pm: &mut Pixmap,
        pts: &[(f32, f32); SNAKE_NODES],
        s: f32,
        expand: f32,
        color: Color,
        hide_tongue: bool,
    ) {
        let mut paint = Paint::default();
        paint.set_color(color);
        paint.anti_alias = true;

        // Tail flat webbing loop anchored directly on pts[5] -> pts[6].
        let mut st = Stroke::default();
        st.width = 7.4 * s + expand * 2.0;
        st.line_cap = LineCap::Round;
        st.line_join = LineJoin::Round;
        if let Some(p) = seg_path(pts[5], pts[6]) {
            pm.stroke_path(&p, &paint, &st, Transform::identity(), None);
        }

        // Neck + 4 diamond pods covering the entire span pts[0] -> pts[5] with zero gap!
        for i in 0..5 {
            let pod_w = if i == 0 { 8.8 * s } else { 10.6 * s } + expand * 0.15;
            let (poly, _) = pod_diamond_poly(pts[i], pts[i + 1], pod_w, 2.2 * s);
            if let Some(p) = poly {
                pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
                let mut bst = Stroke::default();
                bst.width = expand * 2.0;
                bst.line_join = LineJoin::Round;
                bst.line_cap = LineCap::Round;
                pm.stroke_path(&p, &paint, &bst, Transform::identity(), None);
            }
        }

        // Head spade oval.
        let (dir_x, dir_y, nx, ny) = seg_frame(pts[1], pts[0]);
        if let Some(hp) = head_spade_path(pts[0], dir_x, dir_y, nx, ny, s, expand) {
            pm.fill_path(&hp, &paint, FillRule::Winding, Transform::identity(), None);
        }

        // Forked red tongue.
        if !hide_tongue {
            if let Some(tp) = tongue_path(pts[0], dir_x, dir_y, nx, ny, s) {
                let mut tst = Stroke::default();
                tst.width = expand * 2.0;
                tst.line_join = LineJoin::Round;
                tst.line_cap = LineCap::Round;
                pm.fill_path(&tp, &paint, FillRule::Winding, Transform::identity(), None);
                pm.stroke_path(&tp, &paint, &tst, Transform::identity(), None);
            }
        }
    }

    fn draw_tail_loop(&self, pm: &mut Pixmap, a: (f32, f32), b: (f32, f32), s: f32, line_art: bool) {
        let (dx, dy, nx, ny) = seg_frame(a, b);
        let tip = (b.0 + dx * 2.2 * s, b.1 + dy * 2.2 * s);
        let hw = 3.9 * s;
        let iw = 1.65 * s;

        let mut pb = PathBuilder::new();
        pb.move_to(a.0 + nx * hw, a.1 + ny * hw);
        pb.line_to(tip.0 + nx * hw * 0.85, tip.1 + ny * hw * 0.85);
        pb.quad_to(
            tip.0 + dx * 4.5 * s,
            tip.1 + dy * 4.5 * s,
            tip.0 - nx * hw * 0.85,
            tip.1 - ny * hw * 0.85,
        );
        pb.line_to(a.0 - nx * hw, a.1 - ny * hw);
        pb.close();

        if let Some(p) = pb.finish() {
            pm.fill_path(&p, &paint_rgb(YELLOW_BASE), FillRule::Winding, Transform::identity(), None);
            // Crisp upper-edge ribbon highlight (flat crisp webbing, not plush).
            let mut hpb = PathBuilder::new();
            hpb.move_to(a.0 + nx * hw * 0.9, a.1 + ny * hw * 0.9);
            hpb.line_to(tip.0 + nx * hw * 0.8, tip.1 + ny * hw * 0.8);
            if let Some(hp) = hpb.finish() {
                pm.stroke_path(&hp, &paint_rgb(YELLOW_LIT), &stroke_w(1.4 * s), Transform::identity(), None);
            }
            if line_art {
                pm.stroke_path(&p, &paint_rgb(INK_DARK), &stroke_w(1.25 * s), Transform::identity(), None);
            } else {
                pm.stroke_path(&p, &paint_rgba(YELLOW_SHADE, 200), &stroke_w(0.95 * s), Transform::identity(), None);
            }
        }

        // Open slit inside the folded flat yellow webbing loop (darkened inner crease).
        let mut spb = PathBuilder::new();
        let s0 = (a.0 + dx * 3.8 * s, a.1 + dy * 3.8 * s);
        let s1 = (tip.0 - dx * 2.2 * s, tip.1 - dy * 2.2 * s);
        spb.move_to(s0.0 + nx * iw * 0.65, s0.1 + ny * iw * 0.65);
        spb.line_to(s1.0 + nx * iw * 0.65, s1.1 + ny * iw * 0.65);
        spb.line_to(s1.0 - nx * iw * 0.65, s1.1 - ny * iw * 0.65);
        spb.line_to(s0.0 - nx * iw * 0.65, s0.1 - ny * iw * 0.65);
        spb.close();
        if let Some(sp) = spb.finish() {
            pm.fill_path(&sp, &paint_rgb(YELLOW_SHADE), FillRule::Winding, Transform::identity(), None);
            if line_art {
                pm.stroke_path(&sp, &paint_rgba(INK_DARK, 180), &stroke_w(0.75 * s), Transform::identity(), None);
            }
        }
    }

    fn draw_diamond_pod(
        &self,
        pm: &mut Pixmap,
        a: (f32, f32),
        b: (f32, f32),
        s: f32,
        purple_prominent: bool,
        line_art: bool,
        pod_idx: usize,
    ) {
        let (dx, dy, mut nx, mut ny) = seg_frame(a, b);
        // Ensure `n` always points toward screen-up (-Y) so yellow stays dorsal & purple ventral.
        if ny > 0.0 || (ny.abs() < 0.05 && nx < 0.0) {
            nx = -nx;
            ny = -ny;
        }
        let mid = (0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1));
        let half_w = if pod_idx == 4 { 9.8 * s } else { 10.9 * s };
        let pinch = 1.95 * s;

        // Sharp 50/50 split diamond facets (crisp unstuffed fabric shell, zero plush blur).
        let top_peak = (mid.0 + nx * half_w, mid.1 + ny * half_w);
        let bot_peak = (mid.0 - nx * half_w, mid.1 - ny * half_w);
        let a_top = (a.0 + nx * pinch, a.1 + ny * pinch);
        let a_bot = (a.0 - nx * pinch, a.1 - ny * pinch);
        let b_top = (b.0 + nx * pinch, b.1 + ny * pinch);
        let b_bot = (b.0 - nx * pinch, b.1 - ny * pinch);

        // Front/rear triangular origami creases give unmistakable hollow 3D box-pleat feel.
        let (y_front, y_back) = if line_art {
            (YELLOW_BASE, YELLOW_BASE)
        } else {
            (YELLOW_LIT, YELLOW_SHADE)
        };
        let (p_front, p_back) = if line_art {
            (PURPLE_BASE, PURPLE_BASE)
        } else {
            (PURPLE_LIT, PURPLE_SHADE)
        };

        // Bias split seam slightly to show alternating 90° pinched-diamond facets.
        let seam_shift = if purple_prominent { 0.14 * half_w } else { -0.10 * half_w };
        let seam_mid = (mid.0 + nx * seam_shift, mid.1 + ny * seam_shift);

        // Upper yellow half (two crisp facets meeting at center crease).
        fill_tri(pm, a_top, top_peak, seam_mid, y_front);
        fill_tri(pm, top_peak, b_top, seam_mid, y_back);
        fill_tri(pm, a_top, seam_mid, a, YELLOW_BASE);
        fill_tri(pm, b_top, b, seam_mid, YELLOW_SHADE);

        // Lower purple half (two crisp facets meeting at center crease).
        fill_tri(pm, a, seam_mid, a_bot, PURPLE_BASE);
        fill_tri(pm, seam_mid, b, b_bot, PURPLE_SHADE);
        fill_tri(pm, a_bot, seam_mid, bot_peak, p_front);
        fill_tri(pm, seam_mid, b_bot, bot_peak, p_back);

        // Crisp 50/50 longitudinal seam & transverse pinched fold crease.
        let seam_c = if line_art { rgba_c(INK_DARK, 220) } else { Color::from_rgba8(48, 30, 68, 120) };
        if let Some(lp) = seg_path(a, b) {
            pm.stroke_path(&lp, &paint_color(seam_c), &stroke_w((if line_art { 1.15 } else { 0.85 }) * s), Transform::identity(), None);
        }
        let fold_c = if line_art { rgba_c(INK_DARK, 185) } else { Color::from_rgba8(85, 62, 18, 95) };
        if let Some(fp) = seg_path(top_peak, bot_peak) {
            pm.stroke_path(&fp, &paint_color(fold_c), &stroke_w((if line_art { 1.0 } else { 0.75 }) * s), Transform::identity(), None);
        }

        // Outer crisp stitched edges (sharp angular edges — rigid hollow fabric, NOT fuzzy).
        let mut opb = PathBuilder::new();
        opb.move_to(a_top.0, a_top.1);
        opb.line_to(top_peak.0, top_peak.1);
        opb.line_to(b_top.0, b_top.1);
        opb.line_to(b_bot.0, b_bot.1);
        opb.line_to(bot_peak.0, bot_peak.1);
        opb.line_to(a_bot.0, a_bot.1);
        opb.close();
        if let Some(op) = opb.finish() {
            let ec = if line_art { rgb(INK_DARK) } else { Color::from_rgba8(62, 42, 82, 130) };
            pm.stroke_path(&op, &paint_color(ec), &stroke_w((if line_art { 1.25 } else { 0.85 }) * s), Transform::identity(), None);
        }

        // Die-cut hollow treat holes (dark interior cavity + crisp beveled wall rim + inner opposite wall peek!).
        let hole_off_fwd = -dx * 3.2 * s;
        let hole_off_fwdy = -dy * 3.2 * s;
        if pod_idx == 0 {
            // Single neck-pinch hollow treat opening matching dorsal photo.
            let nh = (mid.0 + nx * 3.0 * s, mid.1 + ny * 3.0 * s);
            draw_hollow_treat_hole(pm, nh, dx, dy, nx, ny, 1.75 * s, 1.45 * s, YELLOW_LIT, YELLOW_SHADE, PURPLE_SHADE);
        } else if purple_prominent {
            // Side view purple bulge: paired vertical teardrop/oval treat-hole openings.
            let h1 = (
                mid.0 - nx * 4.8 * s + hole_off_fwd,
                mid.1 - ny * 4.8 * s + hole_off_fwdy,
            );
            let h2 = (
                mid.0 - nx * 4.8 * s - hole_off_fwd,
                mid.1 - ny * 4.8 * s - hole_off_fwdy,
            );
            draw_hollow_treat_hole(pm, h1, dx, dy, nx, ny, 1.75 * s, 2.65 * s, PURPLE_LIT, PURPLE_SHADE, YELLOW_SHADE);
            draw_hollow_treat_hole(pm, h2, dx, dy, nx, ny, 1.85 * s, 2.75 * s, PURPLE_LIT, PURPLE_SHADE, YELLOW_SHADE);
            let yh = (mid.0 + nx * 4.9 * s, mid.1 + ny * 4.9 * s);
            draw_hollow_treat_hole(pm, yh, dx, dy, nx, ny, 2.25 * s, 1.65 * s, YELLOW_LIT, YELLOW_SHADE, PURPLE_SHADE);
        } else {
            // Dorsal view yellow diamond: 2 crisp oval treat-hole openings flanking the fold crease.
            let h1 = (
                mid.0 + nx * 3.8 * s + hole_off_fwd,
                mid.1 + ny * 3.8 * s + hole_off_fwdy,
            );
            let h2 = (
                mid.0 + nx * 3.8 * s - hole_off_fwd,
                mid.1 + ny * 3.8 * s - hole_off_fwdy,
            );
            draw_hollow_treat_hole(pm, h1, dx, dy, nx, ny, 2.4 * s, 1.75 * s, YELLOW_LIT, YELLOW_SHADE, PURPLE_SHADE);
            draw_hollow_treat_hole(pm, h2, dx, dy, nx, ny, 3.0 * s, 2.05 * s, YELLOW_LIT, YELLOW_SHADE, PURPLE_SHADE);
            let ph = (mid.0 - nx * 4.6 * s, mid.1 - ny * 4.6 * s);
            draw_hollow_treat_hole(pm, ph, dx, dy, nx, ny, 1.85 * s, 1.55 * s, PURPLE_LIT, PURPLE_SHADE, YELLOW_SHADE);
        }
    }

    fn draw_head(
        &self,
        pm: &mut Pixmap,
        head: (f32, f32),
        neck: (f32, f32),
        s: f32,
        line_art: bool,
        hide_tongue: bool,
    ) {
        let (dx, dy, mut nx, mut ny) = seg_frame(neck, head);
        if ny > 0.0 || (ny.abs() < 0.05 && nx < 0.0) {
            nx = -nx;
            ny = -ny;
        }

        // Red V-forked flat felt tongue protruding from the 50/50 snout seam.
        if !hide_tongue {
            if let Some(tp) = tongue_path(head, dx, dy, nx, ny, s) {
                pm.fill_path(&tp, &paint_rgb(TONGUE_RED), FillRule::Winding, Transform::identity(), None);
                pm.stroke_path(
                    &tp,
                    &paint_rgba(TONGUE_SHADE, 210),
                    &stroke_w((if line_art { 1.0 } else { 0.7 }) * s),
                    Transform::identity(),
                    None,
                );
            }
        }

        // Blunt rounded cobra-hood spade head: 50/50 yellow top over purple bottom.
        if let Some(full) = head_spade_path(head, dx, dy, nx, ny, s, 0.0) {
            pm.fill_path(&full, &paint_rgb(PURPLE_BASE), FillRule::Winding, Transform::identity(), None);
        }
        if let Some(top_half) = head_top_yellow_path(head, dx, dy, nx, ny, s) {
            pm.fill_path(&top_half, &paint_rgb(YELLOW_BASE), FillRule::Winding, Transform::identity(), None);
            // Crisp upper-front faceted sheen (flat crisp cloth, not soft plush highlight).
            let mut lpb = PathBuilder::new();
            let c0 = (head.0 + dx * 6.5 * s + nx * 6.0 * s, head.1 + dy * 6.5 * s + ny * 6.0 * s);
            let c1 = (head.0 - dx * 2.5 * s + nx * 9.5 * s, head.1 - dy * 2.5 * s + ny * 9.5 * s);
            let c2 = (head.0 - dx * 6.5 * s + nx * 3.8 * s, head.1 - dy * 6.5 * s + ny * 3.8 * s);
            lpb.move_to(c0.0, c0.1);
            lpb.quad_to(c1.0, c1.1, c2.0, c2.1);
            if let Some(lp) = lpb.finish() {
                pm.stroke_path(&lp, &paint_rgb(YELLOW_LIT), &stroke_w(2.2 * s), Transform::identity(), None);
            }
        }

        // Horizontal 50/50 seam line dividing yellow dorsal from purple ventral.
        let s0 = (head.0 - dx * 9.5 * s, head.1 - dy * 9.5 * s);
        let s1 = (head.0 + dx * 10.6 * s, head.1 + dy * 10.6 * s);
        if let Some(sp) = seg_path(s0, s1) {
            let sc = if line_art { rgba_c(INK_DARK, 220) } else { Color::from_rgba8(55, 34, 78, 130) };
            pm.stroke_path(&sp, &paint_color(sc), &stroke_w((if line_art { 1.15 } else { 0.85 }) * s), Transform::identity(), None);
        }

        // Crisp head outline.
        if let Some(full) = head_spade_path(head, dx, dy, nx, ny, s, 0.0) {
            let ec = if line_art { rgb(INK_DARK) } else { Color::from_rgba8(62, 42, 82, 135) };
            pm.stroke_path(&full, &paint_color(ec), &stroke_w((if line_art { 1.3 } else { 0.9 }) * s), Transform::identity(), None);
        }

        // Two simple matte jet-black embroidered oval dorsal eyes (no sclera, no highlight, no nose/smile).
        let e1 = (head.0 + dx * 3.0 * s + nx * 6.2 * s, head.1 + dy * 3.0 * s + ny * 6.2 * s);
        let e2 = (head.0 - dx * 1.4 * s + nx * 7.6 * s, head.1 - dy * 1.4 * s + ny * 7.6 * s);
        for (ex, ey) in [e1, e2] {
            if let Some(ep) = oriented_ellipse(ex, ey, dx, dy, nx, ny, 2.35 * s, 1.55 * s) {
                pm.fill_path(&ep, &paint_rgb(EYE_BLACK), FillRule::Winding, Transform::identity(), None);
            }
        }

        // Clean neck seam between head and pod 1 (neck hole now lives on pod 0).
    }
}

fn seg_frame(a: (f32, f32), b: (f32, f32)) -> (f32, f32, f32, f32) {
    let rx = b.0 - a.0;
    let ry = b.1 - a.1;
    let l = rx.hypot(ry).max(1e-4);
    let dx = rx / l;
    let dy = ry / l;
    (dx, dy, -dy, dx)
}

fn seg_path(a: (f32, f32), b: (f32, f32)) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(a.0, a.1);
    pb.line_to(b.0, b.1);
    pb.finish()
}

fn pod_diamond_poly(
    a: (f32, f32),
    b: (f32, f32),
    half_w: f32,
    pinch: f32,
) -> (Option<Path>, (f32, f32)) {
    let (_, _, nx, ny) = seg_frame(a, b);
    let mid = (0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1));
    let mut pb = PathBuilder::new();
    pb.move_to(a.0 + nx * pinch, a.1 + ny * pinch);
    pb.line_to(mid.0 + nx * half_w, mid.1 + ny * half_w);
    pb.line_to(b.0 + nx * pinch, b.1 + ny * pinch);
    pb.line_to(b.0 - nx * pinch, b.1 - ny * pinch);
    pb.line_to(mid.0 - nx * half_w, mid.1 - ny * half_w);
    pb.line_to(a.0 - nx * pinch, a.1 - ny * pinch);
    pb.close();
    (pb.finish(), mid)
}

fn head_spade_path(
    head: (f32, f32),
    dx: f32,
    dy: f32,
    nx: f32,
    ny: f32,
    s: f32,
    expand: f32,
) -> Option<Path> {
    let rx = 11.4 * s + expand;
    let ry = 10.6 * s + expand;
    let mut pb = PathBuilder::new();
    let tip = (head.0 + dx * rx * 0.96, head.1 + dy * rx * 0.96);
    let back = (head.0 - dx * rx * 0.92, head.1 - dy * rx * 0.92);
    let top_f = (head.0 + dx * rx * 0.55 + nx * ry * 0.98, head.1 + dy * rx * 0.55 + ny * ry * 0.98);
    let top_b = (head.0 - dx * rx * 0.45 + nx * ry * 1.12, head.1 - dy * rx * 0.45 + ny * ry * 1.12);
    let bot_f = (head.0 + dx * rx * 0.55 - nx * ry * 0.88, head.1 + dy * rx * 0.55 - ny * ry * 0.88);
    let bot_b = (head.0 - dx * rx * 0.45 - nx * ry * 0.98, head.1 - dy * rx * 0.45 - ny * ry * 0.98);
    pb.move_to(tip.0, tip.1);
    pb.cubic_to(
        top_f.0, top_f.1,
        top_b.0, top_b.1,
        back.0, back.1,
    );
    pb.cubic_to(
        bot_b.0, bot_b.1,
        bot_f.0, bot_f.1,
        tip.0, tip.1,
    );
    pb.close();
    pb.finish()
}

fn head_top_yellow_path(
    head: (f32, f32),
    dx: f32,
    dy: f32,
    nx: f32,
    ny: f32,
    s: f32,
) -> Option<Path> {
    let rx = 11.4 * s;
    let ry = 10.6 * s;
    let mut pb = PathBuilder::new();
    let tip = (head.0 + dx * rx * 0.96, head.1 + dy * rx * 0.96);
    let back = (head.0 - dx * rx * 0.92, head.1 - dy * rx * 0.92);
    let top_f = (head.0 + dx * rx * 0.55 + nx * ry * 0.98, head.1 + dy * rx * 0.55 + ny * ry * 0.98);
    let top_b = (head.0 - dx * rx * 0.45 + nx * ry * 1.12, head.1 - dy * rx * 0.45 + ny * ry * 1.12);
    pb.move_to(tip.0, tip.1);
    pb.cubic_to(top_f.0, top_f.1, top_b.0, top_b.1, back.0, back.1);
    pb.line_to(tip.0, tip.1);
    pb.close();
    pb.finish()
}

fn tongue_path(
    head: (f32, f32),
    dx: f32,
    dy: f32,
    nx: f32,
    ny: f32,
    s: f32,
) -> Option<Path> {
    let base = (head.0 + dx * 10.2 * s, head.1 + dy * 10.2 * s);
    let len = 15.5 * s;
    let hw = 2.6 * s;
    let notch = (base.0 + dx * len * 0.68, base.1 + dy * len * 0.68);
    let fork_t = (base.0 + dx * len + nx * hw * 1.15, base.1 + dy * len + ny * hw * 1.15);
    let fork_b = (base.0 + dx * len - nx * hw * 1.15, base.1 + dy * len - ny * hw * 1.15);
    let mut pb = PathBuilder::new();
    pb.move_to(base.0 + nx * hw * 0.72, base.1 + ny * hw * 0.72);
    pb.line_to(fork_t.0, fork_t.1);
    pb.line_to(notch.0, notch.1);
    pb.line_to(fork_b.0, fork_b.1);
    pb.line_to(base.0 - nx * hw * 0.72, base.1 - ny * hw * 0.72);
    pb.close();
    pb.finish()
}

/// Draw a die-cut hollow treat opening with a dark interior cavity, a crisp thin
/// fabric wall rim (bright inner lip + shadow bevel), and a faint crescent of the
/// opposite inner shell color so it clearly reads as a *hollow cut-out hole*.
fn draw_hollow_treat_hole(
    pm: &mut Pixmap,
    center: (f32, f32),
    dx: f32,
    dy: f32,
    nx: f32,
    ny: f32,
    rx: f32,
    ry: f32,
    rim_lit: (u8, u8, u8),
    rim_shade: (u8, u8, u8),
    inner_peek: (u8, u8, u8),
) {
    // Outer shadow bevel (fabric edge sloping inward).
    if let Some(outer) = oriented_ellipse(center.0, center.1, dx, dy, nx, ny, rx + 0.95, ry + 0.95) {
        pm.fill_path(&outer, &paint_rgb(rim_shade), FillRule::Winding, Transform::identity(), None);
    }
    // Slight bottom-right bright lip highlighting the thin die-cut fabric thickness.
    if let Some(lip) = oriented_ellipse(
        center.0 - nx * 0.65,
        center.1 - ny * 0.65,
        dx,
        dy,
        nx,
        ny,
        rx + 0.35,
        ry + 0.35,
    ) {
        pm.fill_path(&lip, &paint_rgb(rim_lit), FillRule::Winding, Transform::identity(), None);
    }
    // Deep empty hollow interior cavity.
    if let Some(inner) = oriented_ellipse(center.0, center.1, dx, dy, nx, ny, rx, ry) {
        pm.fill_path(&inner, &paint_rgb(CAVITY_DARK), FillRule::Winding, Transform::identity(), None);
    }
    // Faint crescent of the opposite inner fabric wall visible deep inside the cavity.
    if let Some(peek) = oriented_ellipse(
        center.0 - nx * ry * 0.38,
        center.1 - ny * ry * 0.38,
        dx,
        dy,
        nx,
        ny,
        rx * 0.62,
        ry * 0.42,
    ) {
        pm.fill_path(&peek, &paint_rgba(inner_peek, 135), FillRule::Winding, Transform::identity(), None);
    }
}

fn oriented_ellipse(
    cx: f32,
    cy: f32,
    dx: f32,
    dy: f32,
    nx: f32,
    ny: f32,
    rx: f32,
    ry: f32,
) -> Option<Path> {
    let mut pb = PathBuilder::new();
    const SEGS: usize = 12;
    for i in 0..SEGS {
        let a = (i as f32 / SEGS as f32) * std::f32::consts::TAU;
        let (sa, ca) = a.sin_cos();
        let px = cx + dx * rx * ca + nx * ry * sa;
        let py = cy + dy * rx * ca + ny * ry * sa;
        if i == 0 {
            pb.move_to(px, py);
        } else {
            pb.line_to(px, py);
        }
    }
    pb.close();
    pb.finish()
}

fn fill_tri(pm: &mut Pixmap, a: (f32, f32), b: (f32, f32), c: (f32, f32), col: (u8, u8, u8)) {
    let mut pb = PathBuilder::new();
    pb.move_to(a.0, a.1);
    pb.line_to(b.0, b.1);
    pb.line_to(c.0, c.1);
    pb.close();
    if let Some(p) = pb.finish() {
        pm.fill_path(&p, &paint_rgb(col), FillRule::Winding, Transform::identity(), None);
    }
}

fn dist_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let len2 = vx * vx + vy * vy;
    if len2 < 1e-4 {
        return (px - ax).hypot(py - ay);
    }
    let t = (((px - ax) * vx + (py - ay) * vy) / len2).clamp(0.0, 1.0);
    (px - (ax + vx * t)).hypot(py - (ay + vy * t))
}

#[inline]
fn rgb(c: (u8, u8, u8)) -> Color {
    Color::from_rgba8(c.0, c.1, c.2, 255)
}

#[inline]
fn rgba(r: u8, g: u8, b: u8, a: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::from_rgba8(r, g, b, a));
    p.anti_alias = true;
    p
}

#[inline]
fn rgba_c(c: (u8, u8, u8), a: u8) -> Color {
    Color::from_rgba8(c.0, c.1, c.2, a)
}

#[inline]
fn paint_rgb(c: (u8, u8, u8)) -> Paint<'static> {
    paint_color(rgb(c))
}

#[inline]
fn paint_rgba(c: (u8, u8, u8), a: u8) -> Paint<'static> {
    paint_color(Color::from_rgba8(c.0, c.1, c.2, a))
}

#[inline]
fn paint_color(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c);
    p.anti_alias = true;
    p
}

#[inline]
fn stroke_w(w: f32) -> Stroke {
    let mut st = Stroke::default();
    st.width = w;
    st.line_cap = LineCap::Round;
    st.line_join = LineJoin::Round;
    st
}

/// Export a 2-row (Soft3d top, LineArt bottom) × 6-col preview sheet showcasing
/// the hollow yellow/purple tug snake and Pepper's 5 tug poses.
pub fn render_snake_preview(out_path: &FsPath) -> Result<(), String> {
    use crate::pet::PetId;
    use crate::pose::{sample_clip_for, ClipId, DEG};
    use crate::renderer::RigRenderer;

    let cell_w = 240u32;
    let cell_h = 220u32;
    let cols = 6u32;
    let rows = 2u32;
    let mut sheet = Pixmap::new(cell_w * cols, cell_h * rows)
        .ok_or_else(|| "failed to allocate snake preview sheet".to_string())?;
    sheet.fill(Color::from_rgba8(245, 243, 238, 255));

    let styles = [RenderStyle::Soft3d, RenderStyle::LineArt];
    let mut renderer = RigRenderer::new();

    for (r, &style) in styles.iter().enumerate() {
        renderer.set_style(style);
        let ry = (r as f32) * (cell_h as f32);

        // Col 0: Close-up resting hollow snake with generous margin on both tongue and tail loop.
        {
            let mut tile = Pixmap::new(cell_w, cell_h).ok_or("tile alloc failed")?;
            let mut snake_flat = SnakeToy::new(0.0, 0.0, 800.0, 600.0, 1.05);
            let y_ground = 126.0 / SE;
            for (i, n) in snake_flat.nodes.iter_mut().enumerate() {
                let x = 44.0 + (i as f32) * 24.5;
                let z = y_ground + (if i % 2 == 0 { -8.0 } else { 8.0 });
                *n = SnakeNode::new(x, z, 0.0);
            }
            snake_flat.render_into(&mut tile, 0.0, 0.0, style, false);
            sheet.draw_pixmap(0, ry as i32, tile.as_ref(), &tiny_skia::PixmapPaint::default(), Transform::identity(), None);
        }

        // Cols 1..=5: TugWatch, TugLeap, TugStand, TugSploot, TugShake with Pepper & snake.
        let scenarios: [(ClipId, f32, f32, bool, bool); 5] = [
            (ClipId::TugWatch, 0.35, -72.0 * DEG, true, false),
            (ClipId::TugLeap, 0.36, -78.0 * DEG, true, false),
            (ClipId::TugStand, 0.25, -80.0 * DEG, true, true),
            (ClipId::TugSploot, 0.35, -75.0 * DEG, true, true),
            (ClipId::TugShake, 0.16, -68.0 * DEG, false, true),
        ];

        for (ci, &(clip, ph, yaw, hold_mouse, latched)) in scenarios.iter().enumerate() {
            let mut tile = Pixmap::new(cell_w, cell_h).ok_or("tile alloc failed")?;
            let pet_x = if latched { 164.0 } else { 156.0 };
            let pet_y = 172.0;
            let scale = 1.02;
            let mut pose = sample_clip_for(PetId::Schnauzer, clip, ph, yaw);
            pose.root.yaw = yaw;
            let mut snake = SnakeToy::new(0.0, 0.0, 600.0, 500.0, 0.90);
            // Match renderer's exact profile snout tip so snake head clamps straight into mouth.
            let mouth_world = {
                let head_yaw = pose.root.yaw + pose.head.yaw;
                let fwd = pose.head.z + 21.0;
                let mx = pet_x + (pose.root.x + fwd * head_yaw.sin()) * scale;
                let mdy = pet_y + (pose.root.z + fwd * head_yaw.cos()) * scale * SE;
                let my = (pose.root.y + pose.head.y - 16.0).max(8.0) * scale;
                (mx, mdy, my)
            };
            let mouse = if hold_mouse {
                if latched {
                    Some((28.0, pet_y - 36.0, pet_y))
                } else {
                    Some((88.0, 26.0, pet_y))
                }
            } else {
                None
            };
            let mouth = if latched { Some(mouth_world) } else { None };
            if clip == ClipId::TugShake {
                // Lay the whipping snake out horizontally in mid-air so entire chain stays inside cell.
                for (i, n) in snake.nodes.iter_mut().enumerate() {
                    let x = mouth_world.0 - (i as f32) * snake.seg_lens[0].max(18.0);
                    let z = mouth_world.1 / SE + (if i % 2 == 0 { 10.0 } else { -12.0 });
                    let y = mouth_world.2 + ((i as f32) * 0.9).sin() * 14.0;
                    *n = SnakeNode::new(x, z, y.max(10.0));
                }
                for _ in 0..8 {
                    snake.step(1.0 / 60.0, None, mouth);
                }
            } else {
                for _ in 0..80 {
                    snake.step(1.0 / 60.0, mouse, mouth);
                }
            }
            if latched {
                renderer.render_at(&mut tile, &pose, PetId::Schnauzer, pet_x, pet_y, scale, false);
                snake.render_into(&mut tile, 0.0, 0.0, style, true);
            } else {
                snake.render_into(&mut tile, 0.0, 0.0, style, false);
                renderer.render_at(&mut tile, &pose, PetId::Schnauzer, pet_x, pet_y, scale, false);
            }
            sheet.draw_pixmap(
                ((ci + 1) as u32 * cell_w) as i32,
                ry as i32,
                tile.as_ref(),
                &tiny_skia::PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
    }

    if let Some(parent) = out_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    sheet.save_png(out_path).map_err(|e| e.to_string())
}

/// Export 120 raw RGBA frames (1280x680 @ 20fps, 6.0s) for the v0.4.0 2x2 Hollow Tug Snake showcase GIF:
///   Card 0 (TL): Dangle & Leap Bite
///   Card 1 (TR): Braced Tug & Frog-Leg Sploot
///   Card 2 (BL): Victory Death-Shake
///   Card 3 (BR): Fling & Fetch Snake
pub fn render_snake_promo_2x2(dir: &FsPath) -> Result<(), String> {
    use crate::controller::{PetController, ScreenBounds};
    use crate::pet::PetId;
    use crate::pose::{ClipId, PetPose};
    use crate::renderer::RigRenderer;
    use tiny_skia::{BlendMode, FilterQuality, PixmapPaint};

    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;

    const W: u32 = 1280;
    const H: u32 = 680;
    const CW: u32 = 618;
    const CH: u32 = 294;
    const ML: i32 = 16;
    const MT: i32 = 64;
    const GAP: i32 = 12;
    const TOTAL: usize = 120;
    const SUBSTEPS: usize = 3;
    const DT: f32 = 1.0 / 60.0;
    const SCALE: f32 = 1.12;
    const FLOOR_Y: f32 = 202.0;

    #[derive(Clone)]
    struct CardSnap {
        pose: PetPose,
        fx: f32,
        fy: f32,
        yaw: f32,
        latched: bool,
        nodes: [SnakeNode; SNAKE_NODES],
        dot: Option<(f32, f32)>,
    }

    let make_setup = |px: f32, py: f32, sx_head: f32| -> (PetController, SnakeToy) {
        let mut ctrl = PetController::new(px, py, SCALE);
        ctrl.set_pet(PetId::Schnauzer);
        ctrl.set_icon_interact_enabled(false);
        ctrl.set_screen_bounds(ScreenBounds {
            left: 16.0,
            top: 16.0,
            right: CW as f32 - 16.0,
            bottom: CH as f32 - 12.0,
            clamp_left: true,
            clamp_top: true,
            clamp_right: true,
            clamp_bottom: true,
        });
        ctrl.set_snake_enabled(true);

        let mut snake = SnakeToy::new(0.0, 0.0, CW as f32, CH as f32, SCALE);
        let z0 = py / SE;
        for (i, n) in snake.nodes.iter_mut().enumerate() {
            let x = (sx_head + (i as f32) * 20.0 * SCALE).clamp(snake.bounds.0, snake.bounds.1);
            let z = z0 + (if i % 2 == 0 { -6.0 } else { 6.0 });
            *n = SnakeNode::new(x, z, 0.0);
        }
        snake.begin_grab(py);
        (ctrl, snake)
    };

    let feed_step = |ctrl: &mut PetController,
                     snake: &mut SnakeToy,
                     mouse_hold: Option<(f32, f32, f32)>,
                     mouth_hold: Option<(f32, f32, f32)>,
                     dangling: bool| {
        let info = snake.step(DT, mouse_hold, mouth_hold);
        ctrl.update_snake_state(
            dangling,
            info.head_x,
            info.head_depth_y,
            info.head_y,
            info.pull_dx,
            info.pull_dz,
            info.stretch_px,
            0.0,
        );
        let f = ctrl.step(DT, false);
        (f, info)
    };

    let snap_of = |f: &crate::controller::ControllerFrame, snake: &SnakeToy, dot: Option<(f32, f32)>| CardSnap {
        pose: f.pose.clone(),
        fx: f.x,
        fy: f.y,
        yaw: f.yaw,
        latched: f.tug_latched,
        nodes: snake.nodes,
        dot,
    };

    // Card 0: Dangle & Leap Bite
    let card0: Vec<CardSnap> = {
        let (mut ctrl, mut snake) = make_setup(220.0, 232.0, 315.0);
        let mut mouth_hold = None;
        let mut out = Vec::with_capacity(TOTAL);
        for fi in 0..TOTAL {
            let mut last_dot = None;
            let mut last_f = None;
            for si in 0..SUBSTEPS {
                let u = fi as f32 + si as f32 / SUBSTEPS as f32;
                let (mx, my) = if fi < 26 {
                    // Hold high enough that Pepper stays in Watch tracking the dangling toy.
                    (318.0 + (u * 0.22).sin() * 24.0, 62.0 + (u * 0.16).cos() * 6.0)
                } else if fi < 68 {
                    // Lower into bite zone so Pepper leaps & latches.
                    let t = ((u - 26.0) / 14.0).clamp(0.0, 1.0);
                    let mx = 318.0 + (u * 0.18).sin() * 10.0 - 12.0 * t;
                    let my = 62.0 + (152.0 - 62.0) * t;
                    (mx, my)
                } else {
                    // Pull rightward gently during braced TugStand.
                    let t = ((u - 68.0) / 22.0).clamp(0.0, 1.0);
                    let mx = 306.0 + 132.0 * t + (u * 0.25).sin() * 10.0;
                    let my = 152.0 + (192.0 - 152.0) * t;
                    (mx, my)
                };
                ctrl.pointer_move(mx, my, ctrl.now_ms());
                let (f, _) = feed_step(&mut ctrl, &mut snake, Some((mx, my, 232.0)), mouth_hold, true);
                mouth_hold = f.tug_mouth_world;
                last_dot = Some((mx, my));
                last_f = Some(f);
            }
            out.push(snap_of(last_f.as_ref().unwrap(), &snake, last_dot));
        }
        out
    };

    // Card 1: Braced Tug & Frog-Leg Sploot (record real physics window around TugStand -> TugSploot)
    let card1: Vec<CardSnap> = {
        let (mut ctrl, mut snake) = make_setup(220.0, 232.0, 295.0);
        let mut mouth_hold = None;
        let mut history: Vec<CardSnap> = Vec::with_capacity(600);
        let mut sploot_start: Option<usize> = None;
        // Pre-run latch + capture TugStand -> TugSploot transition
        for tick in 0..1400 {
            let t_s = tick as f32 * DT;
            let (mx, my) = if !ctrl.is_tug_latched() {
                (285.0, 152.0)
            } else {
                (408.0 + (t_s * 3.0).sin() * 18.0, 198.0 + (t_s * 2.2).cos() * 4.0)
            };
            ctrl.pointer_move(mx, my, ctrl.now_ms());
            let (f, _) = feed_step(&mut ctrl, &mut snake, Some((mx, my, 232.0)), mouth_hold, true);
            mouth_hold = f.tug_mouth_world;
            if tick % SUBSTEPS == 0 && ctrl.is_tug_latched() {
                let idx = history.len();
                if sploot_start.is_none() && f.clip == ClipId::TugSploot {
                    sploot_start = Some(idx);
                }
                history.push(snap_of(&f, &snake, Some((mx, my))));
                if let Some(ss_i) = sploot_start {
                    if history.len() >= ss_i + 74 {
                        break;
                    }
                }
            }
        }
        let ss_i = sploot_start.unwrap_or(history.len().saturating_sub(74));
        let start = ss_i.saturating_sub(46);
        let mut out: Vec<CardSnap> = history.into_iter().skip(start).take(TOTAL).collect();
        while out.len() < TOTAL {
            out.push(out.last().unwrap().clone());
        }
        out
    };

    // Card 2: Victory Death-Shake
    let card2: Vec<CardSnap> = {
        let (mut ctrl, mut snake) = make_setup(285.0, 232.0, 345.0);
        let mut mouth_hold = None;
        // Warm up until Pepper is latched firmly in TugStand.
        for _ in 0..240 {
            let (mx, my) = if !ctrl.is_tug_latched() {
                (340.0, 152.0)
            } else {
                (445.0, 196.0)
            };
            ctrl.pointer_move(mx, my, ctrl.now_ms());
            let (f, _) = feed_step(&mut ctrl, &mut snake, Some((mx, my, 232.0)), mouth_hold, true);
            mouth_hold = f.tug_mouth_world;
            if f.clip == ClipId::TugStand {
                break;
            }
        }
        let mut out = Vec::with_capacity(TOTAL);
        for fi in 0..TOTAL {
            let mut last_dot = None;
            let mut last_f = None;
            for _ in 0..SUBSTEPS {
                let holding = fi < 16;
                let mouse_hold = if holding {
                    let mx = 445.0;
                    let my = 196.0;
                    ctrl.pointer_move(mx, my, ctrl.now_ms());
                    last_dot = Some((mx, my));
                    Some((mx, my, 232.0))
                } else {
                    last_dot = None;
                    None
                };
                let (f, _) = feed_step(&mut ctrl, &mut snake, mouse_hold, mouth_hold, holding);
                mouth_hold = f.tug_mouth_world;
                last_f = Some(f);
            }
            out.push(snap_of(last_f.as_ref().unwrap(), &snake, last_dot));
        }
        out
    };

    // Card 3: Fling & Fetch Snake (smooth cinematic time-scale so all 4 phases span the 6s loop)
    let card3: Vec<CardSnap> = {
        const C3_DT: f32 = 0.0115;
        const C3_SUBSTEPS: usize = 2; // 0.023s physics/frame -> 2.76s across 120 frames
        let (mut ctrl, mut snake) = make_setup(96.0, 232.0, 145.0);
        ctrl.pointer_move(96.0, 232.0, ctrl.now_ms());
        let mut mouth_hold = None;
        let mut out = Vec::with_capacity(TOTAL);
        let mut flung = false;
        let mut catch_fi = None;
        let mut return_fi = None;
        let mut drop_fi = None;
        for fi in 0..TOTAL {
            let mut last_dot = Some((96.0, 232.0));
            let mut last_f = None;
            for si in 0..C3_SUBSTEPS {
                let u = fi as f32 + si as f32 / C3_SUBSTEPS as f32;
                let (mouse_hold, dangling) = if fi < 10 {
                    let t = (u / 10.0).clamp(0.0, 1.0);
                    let mx = 116.0 + 108.0 * t;
                    let my = 206.0 - 52.0 * t;
                    last_dot = Some((mx, my));
                    (Some((mx, my, 232.0)), true)
                } else {
                    if !flung {
                        flung = true;
                        snake.fling(900.0, 0.0, 380.0, C3_DT);
                        let (hx, hdy, hy) = snake.head_world();
                        ctrl.on_snake_thrown(hx, hdy, hy);
                        ctrl.pointer_move(96.0, 232.0, ctrl.now_ms());
                    }
                    last_dot = Some((96.0, 232.0));
                    (None, false)
                };
                let info = snake.step(C3_DT, mouse_hold, mouth_hold);
                ctrl.update_snake_state(
                    dangling,
                    info.head_x,
                    info.head_depth_y,
                    info.head_y,
                    info.pull_dx,
                    info.pull_dz,
                    info.stretch_px,
                    0.0,
                );
                let f = ctrl.step(C3_DT, false);
                if f.tug_bite_fired && catch_fi.is_none() {
                    catch_fi = Some(fi);
                }
                if f.tug_latched && return_fi.is_none() && catch_fi.is_some() {
                    return_fi = Some(fi);
                }
                if f.tug_drop_fired && drop_fi.is_none() {
                    drop_fi = Some(fi);
                }
                mouth_hold = f.tug_mouth_world;
                last_f = Some(f);
            }
            out.push(snap_of(last_f.as_ref().unwrap(), &snake, last_dot));
        }
        println!(
            "card3 phases: fling=10 catch={catch_fi:?} return={return_fi:?} drop={drop_fi:?}"
        );
        out
    };

    let draw_dot = |pm: &mut Pixmap, x: f32, y: f32| {
        let mut pb = PathBuilder::new();
        for s in 0..20 {
            let a = s as f32 / 20.0 * std::f32::consts::TAU;
            let px = x + a.cos() * 6.0;
            let py = y + a.sin() * 6.0;
            if s == 0 {
                pb.move_to(px, py);
            } else {
                pb.line_to(px, py);
            }
        }
        pb.close();
        if let Some(p) = pb.finish() {
            pm.fill_path(&p, &paint_rgba(STICKER_WHITE, 245), FillRule::Winding, Transform::identity(), None);
        }
        let mut pb2 = PathBuilder::new();
        for s in 0..20 {
            let a = s as f32 / 20.0 * std::f32::consts::TAU;
            let px = x + a.cos() * 4.2;
            let py = y + a.sin() * 4.2;
            if s == 0 {
                pb2.move_to(px, py);
            } else {
                pb2.line_to(px, py);
            }
        }
        pb2.close();
        if let Some(p) = pb2.finish() {
            pm.fill_path(&p, &paint_rgb((58, 64, 78)), FillRule::Winding, Transform::identity(), None);
        }
    };

    let clear_card = |pm: &mut Pixmap| {
        pm.fill(Color::from_rgba8(246, 248, 252, 255));
        let mut fb = PathBuilder::new();
        fb.push_rect(tiny_skia::Rect::from_xywh(0.0, FLOOR_Y, CW as f32, (CH as f32) - FLOOR_Y).unwrap());
        if let Some(fp) = fb.finish() {
            pm.fill_path(&fp, &paint_rgb((234, 238, 245)), FillRule::Winding, Transform::identity(), None);
        }
        let mut hb = PathBuilder::new();
        hb.move_to(0.0, FLOOR_Y);
        hb.line_to(CW as f32, FLOOR_Y);
        if let Some(hp) = hb.finish() {
            pm.stroke_path(&hp, &paint_rgb((220, 226, 236)), &stroke_w(1.0), Transform::identity(), None);
        }
    };

    let blit_paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::Source,
        quality: FilterQuality::Nearest,
    };

    let mut renderer = RigRenderer::new();
    renderer.set_style(RenderStyle::Soft3d);
    let mut frame = Pixmap::new(W, H).ok_or_else(|| "failed to allocate promo frame".to_string())?;
    let mut card = Pixmap::new(CW, CH).ok_or_else(|| "failed to allocate promo card".to_string())?;
    let mut snake_draw = SnakeToy::new(0.0, 0.0, CW as f32, CH as f32, SCALE);
    let cards: [&[CardSnap]; 4] = [&card0, &card1, &card2, &card3];

    for fi in 0..TOTAL {
        frame.fill(Color::from_rgba8(242, 244, 248, 255));
        for ci in 0..4usize {
            let snap = &cards[ci][fi];
            clear_card(&mut card);
            snake_draw.nodes = snap.nodes;
            let snake_front = if snap.latched {
                snap.yaw.cos() >= -0.15
            } else {
                snake_draw.depth_y() > snap.fy
            };
            if snake_front {
                renderer.render_at(&mut card, &snap.pose, PetId::Schnauzer, snap.fx, snap.fy, SCALE, false);
                snake_draw.render_into(&mut card, 0.0, 0.0, RenderStyle::Soft3d, snap.latched);
            } else {
                snake_draw.render_into(&mut card, 0.0, 0.0, RenderStyle::Soft3d, snap.latched);
                renderer.render_at(&mut card, &snap.pose, PetId::Schnauzer, snap.fx, snap.fy, SCALE, false);
            }
            if let Some((dx, dy)) = snap.dot {
                draw_dot(&mut card, dx, dy);
            }
            let col = (ci % 2) as i32;
            let row = (ci / 2) as i32;
            let ox = ML + col * (CW as i32 + GAP);
            let oy = MT + row * (CH as i32 + GAP);
            frame.draw_pixmap(ox, oy, card.as_ref(), &blit_paint, Transform::identity(), None);
        }
        let path = dir.join(format!("frame_{fi:04}.png"));
        frame.save_png(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snake_chain_preserves_segment_lengths_under_tug_and_renders_both_styles() {
        let mut s = SnakeToy::new(0.0, 0.0, 1200.0, 800.0, 1.16);
        let mouth = (560.0, 420.0, 34.0);
        let mouse = (390.0, 380.0, 420.0);
        s.begin_grab(420.0);
        let mut last_info = SnakeStepInfo::default();
        for _ in 0..90 {
            last_info = s.step(1.0 / 60.0, Some(mouse), Some(mouth));
        }
        for (i, n) in s.nodes.iter().enumerate() {
            assert!(n.x.is_finite() && n.z.is_finite() && n.y.is_finite(), "node {i} NaN/inf");
        }
        assert!(last_info.pull_dx < -0.5, "expected leftward pull vector, got {}", last_info.pull_dx);
        for i in 0..SNAKE_NODES - 1 {
            let a = s.nodes[i];
            let b = s.nodes[i + 1];
            let d = ((b.x - a.x).powi(2) + ((b.z - a.z) * SE).powi(2) + (b.y - a.y).powi(2)).sqrt();
            let err = (d - s.seg_lens[i]).abs();
            assert!(
                err < s.seg_lens[i] * 0.18,
                "seg {i} stretched too much: d={d}, rest={}",
                s.seg_lens[i]
            );
        }

        for style in [RenderStyle::Soft3d, RenderStyle::LineArt] {
            let mut pm = Pixmap::new(360, 260).unwrap();
            let (cx, cy) = s.window_center_screen();
            s.render_into(&mut pm, cx - 180.0, cy - 130.0, style, false);
            let mut yellow = 0usize;
            let mut purple = 0usize;
            let mut red = 0usize;
            let mut dark_hole = 0usize;
            for px in pm.data().chunks_exact(4) {
                if px[3] < 200 {
                    continue;
                }
                let (r, g, b) = (px[0], px[1], px[2]);
                if r > 180 && g > 140 && b < 130 {
                    yellow += 1;
                } else if b > 140 && r > 80 && g < 130 {
                    purple += 1;
                } else if r > 180 && g < 90 && b < 90 {
                    red += 1;
                } else if r < 35 && g < 35 && b < 45 {
                    dark_hole += 1;
                }
            }
            assert!(yellow > 300, "{style:?}: missing yellow dorsal ({yellow})");
            assert!(purple > 300, "{style:?}: missing purple ventral ({purple})");
            assert!(red > 15, "{style:?}: missing red forked tongue ({red})");
            assert!(dark_hole > 15, "{style:?}: missing hollow treat holes ({dark_hole})");
        }
    }

    #[test]
    fn resting_snake_has_zero_drift_over_300_frames() {
        // Part 1: Freshly placed resting snake stays completely still.
        let mut s = SnakeToy::new(0.0, 0.0, 1200.0, 800.0, 1.16);
        let start1: Vec<(f32, f32)> = s.nodes.iter().map(|n| (n.x, n.z)).collect();
        for _ in 0..300 {
            s.step(1.0 / 60.0, None, None);
        }
        let max_drift1 = s
            .nodes
            .iter()
            .zip(start1.iter())
            .map(|(n, &(x0, z0))| (n.x - x0).hypot((n.z - z0) * SE))
            .fold(0.0f32, f32::max);
        assert!(
            max_drift1 < 0.5,
            "fresh resting snake drifted {max_drift1:.3} px over 300 frames"
        );

        // Part 2: Lifted, dropped, and settled snake stays completely still.
        s.begin_grab(460.0);
        for _ in 0..30 {
            s.step(1.0 / 60.0, Some((520.0, 260.0, 460.0)), None);
        }
        for _ in 0..90 {
            s.step(1.0 / 60.0, None, None);
        }
        let start2: Vec<(f32, f32)> = s.nodes.iter().map(|n| (n.x, n.z)).collect();
        for _ in 0..300 {
            s.step(1.0 / 60.0, None, None);
        }
        let max_drift2 = s
            .nodes
            .iter()
            .zip(start2.iter())
            .map(|(n, &(x0, z0))| (n.x - x0).hypot((n.z - z0) * SE))
            .fold(0.0f32, f32::max);
        assert!(
            max_drift2 < 0.5,
            "dropped & settled snake drifted {max_drift2:.3} px over 300 frames"
        );
    }

    #[test]
    fn flung_snake_arcs_across_screen_then_settles_with_zero_drift() {
        let mut s = SnakeToy::new(0.0, 0.0, 1920.0, 1080.0, 0.85);
        let x0 = s.head_world().0;
        s.fling(850.0, 0.0, 360.0, 1.0 / 60.0);
        let mut max_y = 0.0f32;
        for _ in 0..120 {
            let info = s.step(1.0 / 60.0, None, None);
            assert!(
                info.head_x.is_finite() && info.head_depth_y.is_finite() && info.head_y.is_finite(),
                "flung snake produced NaN/inf"
            );
            max_y = max_y.max(info.head_y);
        }
        let travel_x = s.head_world().0 - x0;
        assert!(max_y > 35.0, "flung snake should arc upward (max_y={max_y:.1})");
        assert!(
            travel_x > 220.0,
            "flung snake should fly across screen (travel_x={travel_x:.1})"
        );
        let settled: Vec<(f32, f32)> = s.nodes.iter().map(|n| (n.x, n.z)).collect();
        for _ in 0..180 {
            s.step(1.0 / 60.0, None, None);
        }
        let max_drift = s
            .nodes
            .iter()
            .zip(settled.iter())
            .map(|(n, &(sx, sz))| (n.x - sx).hypot((n.z - sz) * SE))
            .fold(0.0f32, f32::max);
        assert!(
            max_drift < 0.5,
            "flung snake drifted {max_drift:.3} px after settling"
        );
    }

    #[test]
    fn vertical_snake_carry_drapes_sideways_instead_of_vertical_stick() {
        let scale = 0.85;
        let mut s = SnakeToy::new(0.0, 0.0, 1920.0, 1080.0, scale);
        let dt = 1.0 / 60.0;
        let by = 24.0 * scale;

        for (leg, (y0, y1)) in [(300.0f32, 720.0f32), (720.0, 300.0)].iter().enumerate() {
            for i in 0..60 {
                let u = (i + 1) as f32 / 60.0;
                let depth_y = y0 + (y1 - y0) * u;
                s.step(dt, None, Some((600.0, depth_y, by)));
            }
            let pts: Vec<(f32, f32)> = s.nodes.iter().map(|n| n.screen()).collect();
            let min_x = pts.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
            let max_x = pts.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max);
            let min_y = pts.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
            let max_y = pts.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
            let span_x = max_x - min_x;
            let span_y = max_y - min_y;
            assert!(
                span_x > span_y * 1.15,
                "leg {leg} carried snake looks like a vertical stick (span_x={span_x:.1}, span_y={span_y:.1})"
            );
            assert!(
                span_x > 45.0 * scale,
                "leg {leg} carried snake collapsed horizontally (span_x={span_x:.1})"
            );
            for i in 0..SNAKE_NODES - 1 {
                let a = s.nodes[i];
                let b = s.nodes[i + 1];
                let d = ((b.x - a.x).powi(2) + ((b.z - a.z) * SE).powi(2) + (b.y - a.y).powi(2)).sqrt();
                let err = (d - s.seg_lens[i]).abs();
                assert!(
                    err < s.seg_lens[i] * 0.20,
                    "leg {leg} seg {i} stretched too much: d={d:.2}, rest={:.2}",
                    s.seg_lens[i]
                );
            }
        }
    }
}
