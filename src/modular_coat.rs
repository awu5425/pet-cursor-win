use std::f32::consts::TAU;
use std::path::Path;

use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, GradientStop, LinearGradient, Mask, Paint,
    PathBuilder, Pixmap, PixmapPaint, Point, RadialGradient, SpreadMode, Transform,
};

use crate::pet::{PetProfile, RenderStyle};
use crate::pose::{clamp01, mix, ss, ClipId, PetPose, Vec3, DEG};
use crate::renderer::{
    project, round_stroke, solid_paint, stroke_decal, v_add, v_lerp, v_sub, Pt2d, RigRenderer,
    SolvedRig, CE, PART_BODY, PART_EAR_L, PART_EAR_R, PART_TAIL, SE,
};
use crate::spec::{
    AccessoryKind, BrowStyle, EarStyle, FaceMask, MuzzleStyle, PatternKind, PetSpec, SpotRegion,
    TailStyle,
};

#[inline]
fn to_f3(c: [u8; 3]) -> [f32; 3] {
    [c[0] as f32, c[1] as f32, c[2] as f32]
}

#[inline]
fn mix3(c0: [f32; 3], c1: [f32; 3], t: f32) -> [f32; 3] {
    [mix(c0[0], c1[0], t), mix(c0[1], c1[1], t), mix(c0[2], c1[2], t)]
}

#[inline]
fn lin_paint(p0: (f32, f32), p1: (f32, f32), stops: &[(f32, [u8; 3], f32)]) -> Paint<'static> {
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    let grad_stops: Vec<GradientStop> = stops
        .iter()
        .map(|&(pos, col, a)| {
            GradientStop::new(
                pos.clamp(0.0, 1.0),
                Color::from_rgba8(col[0], col[1], col[2], (a.clamp(0.0, 1.0) * 255.0).round() as u8),
            )
        })
        .collect();
    if (p1.0 - p0.0).hypot(p1.1 - p0.1) >= 0.5 {
        if let Some(sh) = LinearGradient::new(
            Point::from_xy(p0.0, p0.1),
            Point::from_xy(p1.0, p1.1),
            grad_stops,
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            paint.shader = sh;
            return paint;
        }
    }
    let (_, col, a) = stops[stops.len() / 2];
    paint.set_color_rgba8(col[0], col[1], col[2], (a.clamp(0.0, 1.0) * 255.0).round() as u8);
    paint
}

#[inline]
fn rad_paint(c: (f32, f32), r: f32, stops: &[(f32, [u8; 3], f32)]) -> Paint<'static> {
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    let grad_stops: Vec<GradientStop> = stops
        .iter()
        .map(|&(pos, col, a)| {
            GradientStop::new(
                pos.clamp(0.0, 1.0),
                Color::from_rgba8(col[0], col[1], col[2], (a.clamp(0.0, 1.0) * 255.0).round() as u8),
            )
        })
        .collect();
    if r >= 0.5 {
        if let Some(sh) = RadialGradient::new(
            Point::from_xy(c.0, c.1),
            Point::from_xy(c.0, c.1),
            r,
            grad_stops,
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            paint.shader = sh;
            return paint;
        }
    }
    let (_, col, a) = stops[0];
    paint.set_color_rgba8(col[0], col[1], col[2], (a.clamp(0.0, 1.0) * 255.0).round() as u8);
    paint
}

#[inline]
fn darken(c: [u8; 3], k: f32) -> [u8; 3] {
    [
        (c[0] as f32 * k).clamp(0.0, 255.0).round() as u8,
        (c[1] as f32 * k).clamp(0.0, 255.0).round() as u8,
        (c[2] as f32 * k).clamp(0.0, 255.0).round() as u8,
    ]
}

#[inline]
fn brighten(c: [u8; 3], k: f32) -> [u8; 3] {
    [
        (c[0] as f32 + (255.0 - c[0] as f32) * k).clamp(0.0, 255.0).round() as u8,
        (c[1] as f32 + (255.0 - c[1] as f32) * k).clamp(0.0, 255.0).round() as u8,
        (c[2] as f32 + (255.0 - c[2] as f32) * k).clamp(0.0, 255.0).round() as u8,
    ]
}

impl RigRenderer {
    #[allow(clippy::too_many_arguments)]
    fn draw_modular_body_legs_3d(
        &mut self,
        pixmap: &mut Pixmap,
        rig: &SolvedRig,
        pose: &PetPose,
        spec: &PetSpec,
        scale: f32,
        xf: Transform,
        mask: &Mask,
        _upright_w: f32,
        chest_cam: f32,
        upright_chest: f32,
        fwd: Vec3,
        side_ax: Vec3,
        down_ax: Vec3,
        front_legs: [bool; 4],
        opacity: f32,
    ) {
        if self.ells.is_empty() || self.gw == 0 || self.gh == 0 || opacity <= 0.01 {
            return;
        }
        let line_art = self.style == RenderStyle::LineArt;
        let a = if line_art {
            if scale > 2.2 { 0.45 } else { 0.60 }
        } else if scale > 2.2 {
            0.48
        } else {
            0.72
        };
        let ix0 = (self.x0 / a).floor() * a;
        let iy0 = (self.y0 / a).floor() * a;
        let lw = ((self.gw as f32 * self.step) / a).ceil() as usize + 2;
        let lh = ((self.gh as f32 * self.step) / a).ceil() as usize + 2;
        let area = lw * lh;
        if area == 0 || lw > 2048 || lh > 2048 {
            return;
        }
        if area > self.coat_cap {
            self.coat_cap = (area as f32 * 1.3).ceil() as usize;
            self.coat_r.resize(self.coat_cap, 0.0);
            self.coat_g.resize(self.coat_cap, 0.0);
            self.coat_b.resize(self.coat_cap, 0.0);
            self.coat_z.resize(self.coat_cap, -1000.0);
            self.coat_u.resize(self.coat_cap, 0.0);
            self.coat_w.resize(self.coat_cap, 0.0);
            self.coat_part.resize(self.coat_cap, 255);
            self.coat_crease.resize(self.coat_cap, 0.0);
        }

        self.coat_r[..area].fill(0.0);
        self.coat_g[..area].fill(0.0);
        self.coat_b[..area].fill(0.0);
        self.coat_z[..area].fill(-1000.0);
        self.coat_u[..area].fill(0.0);
        self.coat_w[..area].fill(0.0);
        self.coat_part[..area].fill(255);
        self.coat_crease[..area].fill(0.0);

        let g_low = (1.0 - ss(17.0, 24.0, rig.pelvis.y - pose.root.y))
            * (1.0 - ss(0.2, 0.6, pose.root.roll.abs()));
        let stand_w = 1.0 - ss(0.05, 0.35, g_low);
        let lie_low = g_low * (1.0 - upright_chest);
        let mid_pt = v_lerp(rig.pelvis, rig.chest, 0.5);
        let mid_q = project(mid_pt);
        let g_top = project(v_add(mid_pt, rig.back, 13.5));
        let g_bot = project(v_add(mid_pt, rig.back, -13.5));
        let body_gx = g_bot.x - g_top.x;
        let body_gy = g_bot.y - g_top.y;
        let body_gl = body_gx.hypot(body_gy);
        let back_flat_w = 1.0 - ss(6.0, 20.0, body_gl);
        let chest_depth = project(rig.chest).depth;
        let pelvis_depth = project(rig.pelvis).depth;

        let chest_vis = upright_chest * ss(-0.32, 0.05, chest_cam);
        let front_w = chest_vis * ss(0.0, 0.40, chest_cam);
        let p_center = v_lerp(
            v_add(v_add(rig.chest, fwd, 10.6), down_ax, 6.0),
            v_add(v_add(rig.chest, fwd, 9.6), down_ax, 14.2),
            0.50,
        );
        let qc = project(p_center);
        let ql = project(v_add(v_add(v_add(rig.chest, fwd, 7.6), side_ax, 9.5), down_ax, 8.8));
        let qr = project(v_add(v_add(v_add(rig.chest, fwd, 7.6), side_ax, -9.5), down_ax, 8.8));
        let ruff_rad = ((ql.x - qr.x).hypot(ql.y - qr.y) * 0.5 + 4.5).max(12.0);

        let p_mid = to_f3(spec.palette.primary);
        let p_light = to_f3(if line_art {
            brighten(spec.palette.resolved_light(), 0.14)
        } else {
            spec.palette.resolved_light()
        });
        let p_dark = to_f3(if line_art {
            brighten(spec.palette.resolved_dark(), 0.16)
        } else {
            spec.palette.resolved_dark()
        });
        let sec = to_f3(spec.palette.secondary);
        let acc = to_f3(spec.palette.accent.unwrap_or_else(|| spec.palette.resolved_dark()));
        let ink = to_f3(spec.palette.ink);

        let body_spots: Vec<_> = spec
            .pattern
            .spots
            .iter()
            .filter(|sp| sp.region == SpotRegion::Body)
            .collect();
        let has_socks = matches!(
            spec.pattern.kind,
            PatternKind::SocksAndChest | PatternKind::Urajiro | PatternKind::BicolorPatches
        );
        let is_colorpoint = spec.pattern.kind == PatternKind::Colorpoint;
        let is_urajiro = spec.pattern.kind == PatternKind::Urajiro;
        let draw_chest_ruff = spec.pattern.chest_ruff;
        let draw_belly_light = spec.pattern.belly_light || is_urajiro;
        let leg_axes: [(f32, f32, f32, f32, f32); 4] = std::array::from_fn(|li| {
            let qh = project(rig.legs[li].hip);
            let qf = project(rig.legs[li].foot);
            let dx = qf.x - qh.x;
            let dy = qf.y - qh.y;
            (qh.x, qh.y, dx, dy, dx * dx + dy * dy)
        });

        // Precompute torso frame basis for 3D spot projection
        let spine_vec = v_sub(rig.chest, rig.pelvis);
        let spine_len = (spine_vec.x * spine_vec.x + spine_vec.y * spine_vec.y + spine_vec.z * spine_vec.z)
            .sqrt()
            .max(1.0);
        let spine_dir = Vec3::new(spine_vec.x / spine_len, spine_vec.y / spine_len, spine_vec.z / spine_len);
        let up_dir = rig.back;

        for el in &self.ells {
            if el.part > 4 {
                continue;
            }
            if el.part >= 1 && front_legs[(el.part - 1) as usize] {
                continue;
            }
            let hw = el.oq.max(0.0).sqrt();
            let hh = el.jq.max(0.0).sqrt();
            let v = el.h_depth.max(0.001);
            let x_start = ((el.mx - hw - ix0) / a).ceil().max(0.0) as isize;
            let x_end = ((el.mx + hw - ix0) / a).floor().min(lw as f32 - 1.0) as isize;
            let y_start = ((el.my - hh - iy0) / a).ceil().max(0.0) as isize;
            let y_end = ((el.my + hh - iy0) / a).floor().min(lh as f32 - 1.0) as isize;
            if x_start > x_end || y_start > y_end {
                continue;
            }
            let eu = el.u;
            let is_body = el.part == PART_BODY as u8;
            let is_front = el.part == 1 || el.part == 2;
            let torso_ref_z = if is_front { chest_depth } else { pelvis_depth };

            for row in y_start..=y_end {
                let py = iy0 + row as f32 * a;
                let oa = py - el.my;
                let row_off = row as usize * lw;
                for col in x_start..=x_end {
                    let px = ix0 + col as f32 * a;
                    let qa = px - el.mx;
                    let eq = el.av * qa + el.mv * oa;
                    let eq_y = el.mv * qa + el.dv * oa;
                    let fq = 1.0 - qa * eq - oa * eq_y;
                    if fq <= 0.0 {
                        continue;
                    }
                    let av = (fq * v).sqrt();
                    let cv = el.mz + el.mvt * qa + el.wt * oa + av;

                    let (cr, cg, cb) = if is_body {
                        let raw_bt = if body_gl > 1e-3 {
                            (((px - g_top.x) * body_gx + (py - g_top.y) * body_gy)
                                / (body_gl * body_gl.max(22.0))
                                + 0.5 * (1.0 - (body_gl / 22.0).min(1.0)))
                            .clamp(0.0, 1.0)
                        } else {
                            0.32
                        };
                        let vert_bt = ((py - (mid_q.y - 16.0)) / 32.0).clamp(0.0, 1.0) * 0.65;
                        let bt = mix(raw_bt, vert_bt, back_flat_w);
                        let mut c = if is_colorpoint {
                            let saddle = (1.0 - ss(0.15, 0.72, bt)) * ss(0.05, 0.45, eu) * (1.0 - ss(0.88, 1.25, eu));
                            let base_c = mix3(p_light, p_mid, bt * 0.45);
                            mix3(base_c, acc, saddle * 0.32)
                        } else if line_art {
                            if bt < 0.45 {
                                mix3(p_dark, p_mid, bt / 0.45)
                            } else {
                                mix3(p_mid, p_light, (bt - 0.45) / 0.55)
                            }
                        } else if bt < 0.38 {
                            mix3(p_dark, p_mid, bt / 0.38)
                        } else {
                            mix3(p_mid, p_light, (bt - 0.38) / 0.62)
                        };
                        if draw_belly_light && !is_colorpoint {
                            let belly_t = if is_urajiro {
                                ss(0.46, 0.76, bt)
                            } else {
                                ss(0.60, 0.90, bt)
                            };
                            // Constrain belly highlight away from rear rump under tail (eu near 0)
                            let rump_fade = ss(0.16, 0.42, eu);
                            let belly_a = belly_t * rump_fade * if line_art { 0.92 } else { 0.78 } * (1.0 - back_flat_w * 0.85);
                            c = mix3(c, sec, belly_a);
                        }
                        if draw_chest_ruff {
                            let chest_u = ss(0.32, 0.56, eu);
                            if chest_vis > 0.02 && chest_u > 0.001 {
                                let d_br = (px - qc.x).hypot(py - qc.y) / 14.5;
                                let a_br = (1.0 - ss(if line_art { 0.42 } else { 0.14 }, 1.0, d_br)) * chest_vis;
                                let a_rf = if front_w > 0.02 {
                                    let d_rf = ((px - qc.x) / (ruff_rad * 1.12))
                                        .hypot((py - (qc.y + 1.0)) / (ruff_rad * 0.98));
                                    (1.0 - ss(if line_art { 0.42 } else { 0.12 }, 1.0, d_rf)) * front_w
                                } else {
                                    0.0
                                };
                                let wa = a_br.max(a_rf) * chest_u;
                                c = mix3(c, sec, wa);
                            }
                        }
                        // 3D torso-local patches (cow spots / calicoPatches)
                        if !body_spots.is_empty() {
                            // Invert orthographic projection (SE/CE) to recover 3D surface point
                            let wy = cv * SE - py * CE;
                            let wz = cv * CE + py * SE;
                            let rel = Vec3::new(px - rig.pelvis.x, wy - rig.pelvis.y, wz - rig.pelvis.z);
                            let st = ((rel.x * spine_dir.x + rel.y * spine_dir.y + rel.z * spine_dir.z) / spine_len)
                                .clamp(-0.2, 1.4);
                            let sd = ((rel.x * side_ax.x + rel.y * side_ax.y + rel.z * side_ax.z) / 16.0)
                                .clamp(-1.4, 1.4);
                            let ud = ((rel.x * up_dir.x + rel.y * up_dir.y + rel.z * up_dir.z) / 16.0)
                                .clamp(-1.4, 1.4);
                            for sp in &body_spots {
                                let ds = (st - sp.pos[0]) * 1.15;
                                let du = ud - sp.pos[1];
                                let dx_s = sd - sp.pos[2];
                                let d = (ds * ds + du * du + dx_s * dx_s).sqrt();
                                let edge = (sp.radius * sp.softness.max(0.08)).max(0.04);
                                let sa = 1.0 - ss((sp.radius - edge).max(0.0), sp.radius + edge * 0.5, d);
                                if sa > 0.002 {
                                    c = mix3(c, to_f3(sp.color), sa);
                                }
                            }
                        }
                        (c[0], c[1], c[2])
                    } else {
                        let li = (el.part - 1) as usize;
                        let (hx, hy, dx, dy, len2) = leg_axes[li];
                        let leg_t = if len2 >= 16.0 {
                            (((px - hx) * dx + (py - hy) * dy) / len2).clamp(0.0, 1.0)
                        } else {
                            eu
                        };
                        let sock_cut = if is_front {
                            spec.pattern.sock_height_front
                        } else {
                            spec.pattern.sock_height_back
                        };
                        let c = if is_colorpoint {
                            let pt_t = ss((1.0 - sock_cut - 0.16).max(0.0), (1.0 - sock_cut + 0.16).min(1.0), leg_t);
                            mix3(p_light, acc, pt_t)
                        } else if has_socks && sock_cut > 0.02 {
                            let cut = 1.0 - sock_cut;
                            let upper = mix3(p_mid, p_light, (leg_t / (cut + 0.08).max(0.1)).clamp(0.0, 1.0));
                            let band = if line_art { 0.11 } else { 0.18 };
                            let sock = ss((cut - band).max(0.0), (cut + band).min(1.0), leg_t);
                            mix3(upper, sec, sock)
                        } else {
                            mix3(p_mid, p_light, leg_t * 0.72)
                        };
                        let far_t = ss(2.2, 10.5, torso_ref_z - cv) * stand_w;
                        (
                            c[0] * mix(1.0, 0.87, far_t),
                            c[1] * mix(1.0, 0.89, far_t),
                            c[2] * mix(1.0, 0.93, far_t),
                        )
                    };

                    let idx = row_off + col as usize;
                    let old_p = self.coat_part[idx];
                    if old_p == 255 {
                        self.coat_r[idx] = cr;
                        self.coat_g[idx] = cg;
                        self.coat_b[idx] = cb;
                        self.coat_u[idx] = eu;
                        self.coat_w[idx] = 1.0;
                        self.coat_z[idx] = cv;
                        self.coat_part[idx] = el.part;
                    } else if line_art {
                        if cv > self.coat_z[idx] {
                            self.coat_r[idx] = cr;
                            self.coat_g[idx] = cg;
                            self.coat_b[idx] = cb;
                            self.coat_u[idx] = eu;
                            self.coat_w[idx] = 1.0;
                            self.coat_z[idx] = cv;
                            self.coat_part[idx] = el.part;
                        }
                    } else {
                        let kv = cv - self.coat_z[idx];
                        let sigma = if old_p == el.part { 1.8 } else { 0.85 };
                        if kv > 0.0 {
                            let zq = if kv > 6.0 { 0.0 } else { (-kv / sigma).exp() };
                            self.coat_r[idx] = self.coat_r[idx] * zq + cr;
                            self.coat_g[idx] = self.coat_g[idx] * zq + cg;
                            self.coat_b[idx] = self.coat_b[idx] * zq + cb;
                            self.coat_u[idx] = self.coat_u[idx] * zq + eu;
                            self.coat_w[idx] = self.coat_w[idx] * zq + 1.0;
                            self.coat_z[idx] = cv;
                            self.coat_part[idx] = el.part;
                        } else if kv > -4.8 {
                            let zq = (kv / sigma).exp();
                            self.coat_r[idx] += cr * zq;
                            self.coat_g[idx] += cg * zq;
                            self.coat_b[idx] += cb * zq;
                            self.coat_u[idx] += eu * zq;
                            self.coat_w[idx] += zq;
                        }
                    }
                }
            }
        }

        for idx in 0..area {
            if self.coat_part[idx] != 255 && self.coat_w[idx] > 0.0 {
                let inv_w = 1.0 / self.coat_w[idx];
                self.coat_r[idx] *= inv_w;
                self.coat_g[idx] *= inv_w;
                self.coat_b[idx] *= inv_w;
                self.coat_u[idx] *= inv_w;
                self.coat_w[idx] = 1.0;
            } else {
                self.coat_w[idx] = 0.0;
            }
        }
        // Symmetric Sit Front keyhole merge in LineArt
        if line_art && upright_chest > 0.3 {
            for row in 0..lh {
                let base = row * lw;
                let mut col = 0usize;
                while col < lw {
                    if self.coat_part[base + col] != PART_BODY as u8 {
                        col += 1;
                        continue;
                    }
                    let c0 = col;
                    while col < lw && self.coat_part[base + col] == PART_BODY as u8 {
                        col += 1;
                    }
                    let c1 = col - 1;
                    if c1 - c0 + 1 <= 12 && c0 > 0 && c1 + 1 < lw {
                        let li = base + c0 - 1;
                        let ri = base + c1 + 1;
                        let pl = self.coat_part[li];
                        let pr = self.coat_part[ri];
                        if (pl == 1 || pl == 2)
                            && (pr == 1 || pr == 2)
                            && pl != pr
                            && (self.coat_u[li] >= 0.20 || self.coat_u[ri] >= 0.20)
                        {
                            let mid = (c0 + c1) / 2;
                            for c in c0..=c1 {
                                let src = if c <= mid { li } else { ri };
                                let dst = base + c;
                                self.coat_part[dst] = self.coat_part[src];
                                self.coat_r[dst] = self.coat_r[src];
                                self.coat_g[dst] = self.coat_g[src];
                                self.coat_b[dst] = self.coat_b[src];
                                self.coat_u[dst] = self.coat_u[src];
                                self.coat_z[dst] = self.coat_z[src];
                            }
                        }
                    }
                }
            }
        }

        let side_max = lw.max(lh);
        if self.lit_tmp.len() < side_max {
            self.lit_tmp.resize(side_max, 0.0);
        }
        let blur_coat_chan = |buf: &mut [f32], wt: &[f32], tmp: &mut [f32], passes: usize| {
            for _ in 0..passes {
                for row in 0..lh {
                    let base = row * lw;
                    for col in 0..lw {
                        let k = base + col;
                        let mut sum = buf[k] * wt[k] * 2.0;
                        let mut wsum = wt[k] * 2.0;
                        if col > 0 { sum += buf[k - 1] * wt[k - 1]; wsum += wt[k - 1]; }
                        if col + 1 < lw { sum += buf[k + 1] * wt[k + 1]; wsum += wt[k + 1]; }
                        tmp[col] = if wsum > 0.001 { sum / wsum } else { buf[k] };
                    }
                    buf[base..base + lw].copy_from_slice(&tmp[..lw]);
                }
                for col in 0..lw {
                    for row in 0..lh {
                        let k = row * lw + col;
                        let mut sum = buf[k] * wt[k] * 2.0;
                        let mut wsum = wt[k] * 2.0;
                        if row > 0 { sum += buf[k - lw] * wt[k - lw]; wsum += wt[k - lw]; }
                        if row + 1 < lh { sum += buf[k + lw] * wt[k + lw]; wsum += wt[k + lw]; }
                        tmp[row] = if wsum > 0.001 { sum / wsum } else { buf[k] };
                    }
                    for row in 0..lh {
                        buf[row * lw + col] = tmp[row];
                    }
                }
            }
        };
        let coat_passes = if line_art { 0 } else if scale > 2.2 { 2 } else { 1 };
        blur_coat_chan(&mut self.coat_r[..area], &self.coat_w[..area], &mut self.lit_tmp, coat_passes);
        blur_coat_chan(&mut self.coat_g[..area], &self.coat_w[..area], &mut self.lit_tmp, coat_passes);
        blur_coat_chan(&mut self.coat_b[..area], &self.coat_w[..area], &mut self.lit_tmp, coat_passes);

        let pose_crease = mix(1.0, if line_art { 0.58 } else { 0.30 }, g_low);
        let max_dist = if line_art { 1.48 } else { 2.25 };
        for row in 0..lh {
            for col in 0..lw {
                let idx = row * lw + col;
                let p0 = self.coat_part[idx];
                if p0 == 255 {
                    continue;
                }
                let z0 = self.coat_z[idx];
                let u0 = self.coat_u[idx];
                let mut best = 0.0f32;
                let r_lo = row.saturating_sub(2);
                let r_hi = (row + 2).min(lh - 1);
                let c_lo = col.saturating_sub(2);
                let c_hi = (col + 2).min(lw - 1);
                for nr in r_lo..=r_hi {
                    let dr = (nr as isize - row as isize) as f32;
                    for nc in c_lo..=c_hi {
                        if nr == row && nc == col {
                            continue;
                        }
                        let dc = (nc as isize - col as isize) as f32;
                        let dist = dr.hypot(dc);
                        if dist > max_dist {
                            continue;
                        }
                        let nidx = nr * lw + nc;
                        let p1 = self.coat_part[nidx];
                        if p1 == 255 || p1 == p0 {
                            continue;
                        }
                        let z1 = self.coat_z[nidx];
                        let dz_occ = (z1 - z0).max(0.0);
                        let dz_front = (z0 - z1).max(0.0);
                        let fw = if line_art {
                            1.0 - ss(0.75, 1.48, dist)
                        } else {
                            1.0 - ss(0.85, 2.25, dist)
                        };
                        let c = if (1..=4).contains(&p0) && (1..=4).contains(&p1) {
                            if line_art {
                                let mut lc = (ss(1.6, 5.5, dz_occ) * 0.85 * mix(1.0, 0.65, lie_low))
                                    .max(ss(2.0, 6.0, dz_front) * 0.42 * mix(1.0, 0.65, lie_low));
                                let adj_leg_c = mix(0.56, 0.72, g_low * upright_chest);
                                lc = lc.max(adj_leg_c * ss(0.28, 0.46, u0));
                                lc
                            } else {
                                let mut lc = (ss(1.6, 9.5, dz_occ) * 0.64 * mix(1.0, 0.45, lie_low))
                                    .max(ss(2.2, 10.5, dz_front) * 0.28 * mix(1.0, 0.40, lie_low));
                                if dz_occ <= 1.8 && dz_front <= 2.2 {
                                    let sit_paw_c = mix(0.28, 0.46, g_low * upright_chest);
                                    lc = lc.max(sit_paw_c * ss(0.42, 0.76, u0));
                                }
                                lc
                            }
                        } else if line_art {
                            ss(3.4, 8.5, dz_occ) * 0.82 * pose_crease
                        } else {
                            (ss(4.8, 14.0, dz_occ) * 0.50 * pose_crease)
                                .max(ss(5.8, 14.5, dz_front) * 0.16 * pose_crease)
                        } * fw;
                        if c > best {
                            best = c;
                        }
                    }
                }
                self.coat_crease[idx] = best;
            }
        }
        // Smooth crease anti-aliasing in both styles (coat colors remain crisp hard Z-winner in LineArt)
        blur_coat_chan(&mut self.coat_crease[..area], &self.coat_w[..area], &mut self.lit_tmp, 1);
        let ca_max = if line_art { 0.82 } else { 0.58 };
        for idx in 0..area {
            if self.coat_part[idx] != 255 {
                let ca = self.coat_crease[idx].clamp(0.0, ca_max);
                if ca > 0.001 {
                    self.coat_r[idx] = mix(self.coat_r[idx], ink[0], ca);
                    self.coat_g[idx] = mix(self.coat_g[idx], ink[1], ca);
                    self.coat_b[idx] = mix(self.coat_b[idx], ink[2], ca);
                }
            }
        }

        // Gap-fill dilation for unhit smin pixels
        for _ in 0..10 {
            let mut any_filled = false;
            for row in 0..lh {
                let base = row * lw;
                for col in 0..lw {
                    let idx = base + col;
                    if self.coat_w[idx] > 0.0 {
                        continue;
                    }
                    let mut sr = 0.0f32;
                    let mut sg = 0.0f32;
                    let mut sb = 0.0f32;
                    let mut cnt = 0.0f32;
                    if col > 0 && self.coat_w[idx - 1] >= 0.9 {
                        sr += self.coat_r[idx - 1]; sg += self.coat_g[idx - 1]; sb += self.coat_b[idx - 1]; cnt += 1.0;
                    }
                    if col + 1 < lw && self.coat_w[idx + 1] >= 0.9 {
                        sr += self.coat_r[idx + 1]; sg += self.coat_g[idx + 1]; sb += self.coat_b[idx + 1]; cnt += 1.0;
                    }
                    if row > 0 && self.coat_w[idx - lw] >= 0.9 {
                        sr += self.coat_r[idx - lw]; sg += self.coat_g[idx - lw]; sb += self.coat_b[idx - lw]; cnt += 1.0;
                    }
                    if row + 1 < lh && self.coat_w[idx + lw] >= 0.9 {
                        sr += self.coat_r[idx + lw]; sg += self.coat_g[idx + lw]; sb += self.coat_b[idx + lw]; cnt += 1.0;
                    }
                    if cnt > 0.0 {
                        self.coat_r[idx] = sr / cnt;
                        self.coat_g[idx] = sg / cnt;
                        self.coat_b[idx] = sb / cnt;
                        self.coat_w[idx] = 0.25;
                        any_filled = true;
                    }
                }
            }
            if !any_filled {
                break;
            }
            for idx in 0..area {
                if self.coat_w[idx] > 0.0 && self.coat_w[idx] < 0.9 {
                    self.coat_w[idx] = 1.0;
                }
            }
        }

        let needs_alloc = match self.coat_pm.as_ref() {
            Some(pm) => pm.width() != lw as u32 || pm.height() != lh as u32,
            None => true,
        };
        if needs_alloc {
            self.coat_pm = Pixmap::new(lw as u32, lh as u32);
        }
        let Some(ref mut pm) = self.coat_pm else {
            return;
        };
        let data = pm.data_mut();
        let fallback = if line_art { spec.palette.resolved_light() } else { spec.palette.primary };
        for idx in 0..area {
            let o = idx * 4;
            if self.coat_w[idx] > 0.0 {
                data[o] = self.coat_r[idx].clamp(0.0, 255.0).round() as u8;
                data[o + 1] = self.coat_g[idx].clamp(0.0, 255.0).round() as u8;
                data[o + 2] = self.coat_b[idx].clamp(0.0, 255.0).round() as u8;
                data[o + 3] = 255;
            } else {
                data[o] = fallback[0];
                data[o + 1] = fallback[1];
                data[o + 2] = fallback[2];
                data[o + 3] = 255;
            }
        }
        let paint = PixmapPaint {
            opacity,
            blend_mode: BlendMode::SourceOver,
            quality: FilterQuality::Bilinear,
        };
        let lxf = xf.pre_concat(Transform::from_row(a, 0.0, 0.0, a, ix0 - a * 0.5, iy0 - a * 0.5));
        pixmap.draw_pixmap(0, 0, pm.as_ref(), &paint, lxf, Some(mask));

        if fwd.z > -0.1 {
            for li in 0..4 {
                if front_legs[li] || !rig.legs[li].front || rig.legs[li].paw.y - pose.root.y > 14.0 {
                    continue;
                }
                let fq = project(rig.legs[li].foot);
                let col_i = ((fq.x - ix0) / a).round() as isize;
                let row_i = ((fq.y - iy0) / a).round() as isize;
                if col_i < 0 || row_i < 0 || col_i >= lw as isize || row_i >= lh as isize {
                    continue;
                }
                let foot_far = ss(2.0, 11.5, rig.chest.z - rig.legs[li].foot.z) * stand_w;
                if foot_far >= 0.45 {
                    continue;
                }
                let target_p = (1 + li) as u8;
                let mut vis_paw = false;
                for dr in -1..=1isize {
                    let nr = row_i + dr;
                    if nr < 0 || nr >= lh as isize { continue; }
                    for dc in -1..=1isize {
                        let nc = col_i + dc;
                        if nc < 0 || nc >= lw as isize { continue; }
                        if self.coat_part[nr as usize * lw + nc as usize] == target_p {
                            vis_paw = true;
                            break;
                        }
                    }
                    if vis_paw { break; }
                }
                if !vis_paw {
                    continue;
                }
                for dx in [-2.3f32, 2.0f32] {
                    let mut tb = PathBuilder::new();
                    tb.move_to(fq.x + dx, fq.y + 0.8);
                    tb.line_to(fq.x + dx * 0.85, fq.y + 4.0);
                    if let Some(tp) = tb.finish() {
                        let ta = if line_art { 0.84 * opacity } else { 0.54 * opacity };
                        let tw = if line_art { 1.0 } else { 0.86 };
                        pixmap.stroke_path(&tp, &solid_paint(spec.palette.ink, ta), &round_stroke(tw), xf, Some(mask));
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_modular_coat(
        &mut self,
        pixmap: &mut Pixmap,
        rig: &SolvedRig,
        pose: &PetPose,
        spec: &PetSpec,
        profile: &PetProfile,
        scale: f32,
        xf: Transform,
        _hi: bool,
        mask: &Mask,
    ) {
        let ell_paint = |pixmap: &mut Pixmap, p: Vec3, rx: f32, ry: f32, paint: &Paint<'_>| {
            let q = project(p);
            let mut pb = PathBuilder::new();
            for s in 0..28 {
                let ang = s as f32 / 28.0 * TAU;
                let px = q.x + ang.cos() * rx;
                let py = q.y + ang.sin() * ry;
                if s == 0 { pb.move_to(px, py); } else { pb.line_to(px, py); }
            }
            pb.close();
            if let Some(fp) = pb.finish() {
                pixmap.fill_path(&fp, paint, FillRule::Winding, xf, Some(mask));
            }
        };
        let ell_at = |pixmap: &mut Pixmap, p: Vec3, rx: f32, ry: f32, col: [u8; 3], a: f32| {
            ell_paint(pixmap, p, rx, ry, &solid_paint(col, a));
        };
        let cap_to_p = |pixmap: &mut Pixmap, p0: Vec3, p1: Vec3, w: f32, paint: &Paint<'_>| {
            let p_a = project(p0);
            let p_b = project(p1);
            let mut pb = PathBuilder::new();
            pb.move_to(p_a.x, p_a.y);
            pb.line_to(p_b.x, p_b.y);
            if let Some(fp) = pb.finish() {
                pixmap.stroke_path(&fp, paint, &round_stroke(w), xf, Some(mask));
            }
        };
        let cap_to_a = |pixmap: &mut Pixmap, p0: Vec3, p1: Vec3, w: f32, col: [u8; 3], a: f32| {
            cap_to_p(pixmap, p0, p1, w, &solid_paint(col, a));
        };

        let line_art = self.style == RenderStyle::LineArt;
        let prim = spec.palette.primary;
        let p_light = if line_art { brighten(spec.palette.resolved_light(), 0.14) } else { spec.palette.resolved_light() };
        let p_dark = if line_art { brighten(spec.palette.resolved_dark(), 0.16) } else { spec.palette.resolved_dark() };
        let sec = spec.palette.secondary;
        let acc = spec.palette.accent.unwrap_or_else(|| spec.palette.resolved_dark());
        let ink = spec.palette.ink;
        let hs = profile.head_scale;
        let is_colorpoint = spec.pattern.kind == PatternKind::Colorpoint;
        let has_socks = matches!(
            spec.pattern.kind,
            PatternKind::SocksAndChest | PatternKind::Urajiro | PatternKind::BicolorPatches
        );

        let rolled = pose.root.roll.abs() > 1.2;
        let roll_w = ss(0.85, 1.95, pose.root.roll.abs());
        let upright_w = 1.0 - roll_w;

        let fwd = rig.frame.dir(Vec3::new(0.0, 0.0, 1.0));
        let side_ax = rig.frame.dir(Vec3::new(1.0, 0.0, 0.0));
        let down_ax = rig.frame.dir(Vec3::new(0.0, -1.0, 0.0));
        let chest_cam = fwd.y * SE + fwd.z * CE;
        let upright_chest = ss(16.0, 24.0, pose.chest.y);

        let leg_tol = if rolled { 3.2 } else { 2.6 };
        let head_depth = project(rig.head).depth;
        let head_face_depth = project(rig.hp(0.0, -4.0, 20.0)).depth;
        let mut leg_order = [0usize, 1, 2, 3];
        let mut leg_depths = [0.0f32; 4];
        let mut front_legs = [false; 4];
        for i in 0..4 {
            let lg = rig.legs[i];
            leg_depths[i] = lg.hip.z * 0.55 + lg.paw.z * 0.45 - (lg.paw.y - pose.root.y) * 0.50
                + if lg.front { 1.5 * chest_cam } else { -1.5 * chest_cam };
            front_legs[i] = if rolled {
                project(lg.paw).depth > head_depth + 2.0
            } else {
                !lg.front && (lg.paw.y - pose.root.y) > 22.0 && project(lg.paw).depth > head_face_depth + 1.5
            };
        }
        leg_order.sort_by(|&a, &b| leg_depths[a].total_cmp(&leg_depths[b]));

        if !rolled {
            self.draw_modular_body_legs_3d(
                pixmap, rig, pose, spec, scale, xf, mask,
                upright_w, chest_cam, upright_chest, fwd, side_ax, down_ax, front_legs, 1.0,
            );
        } else if upright_w > 0.02 {
            self.draw_modular_body_legs_3d(
                pixmap, rig, pose, spec, scale, xf, mask,
                upright_w, chest_cam, upright_chest, fwd, side_ax, down_ax, front_legs, upright_w,
            );
        }

        let vis = |p: Vec3, part_idx: usize, tol: f32| -> bool {
            let q = project(p);
            let occ = self.depth_at(q.x, q.y, 1u32 << (part_idx as u32));
            occ <= q.depth + tol
        };
        let vis_body = |p: Vec3, tol: f32| -> bool {
            let q = project(p);
            let occ = self.depth_at(q.x, q.y, !(1u32 << (PART_BODY as u32)));
            occ <= q.depth + tol
        };
        const LEG_OCC_MASK: u32 = !((1u32 << (PART_BODY as u32))
            | (1u32 << (PART_SKULL_U8 as u32))
            | (1u32 << (PART_EAR_L as u32))
            | (1u32 << (PART_EAR_R as u32)));
        let vis_leg = |p: Vec3, tol: f32, in_front: bool| -> bool {
            if rolled || in_front {
                vis_body(p, tol)
            } else {
                let q = project(p);
                let occ = self.depth_at(q.x, q.y, LEG_OCC_MASK);
                occ <= q.depth + tol
            }
        };

        let draw_leg = |pixmap: &mut Pixmap, li: usize, in_front_of_head: bool| {
            let lg = rig.legs[li];
            let h_to_k_50 = v_lerp(lg.hip, lg.knee, 0.50);
            let k_to_p_72 = v_lerp(lg.knee, lg.paw, 0.72);
            let hip_ok = vis_leg(h_to_k_50, profile.paw + leg_tol, in_front_of_head);
            let knee_ok = vis_leg(lg.knee, profile.paw + leg_tol, in_front_of_head);
            let mid_ok = vis_leg(v_lerp(lg.knee, lg.paw, 0.5), profile.paw + leg_tol - 0.3, in_front_of_head);
            let paw_ok = vis_leg(lg.paw, profile.paw + leg_tol - 0.3, in_front_of_head);
            let foot_ok = vis_leg(lg.foot, profile.foot[0] + leg_tol, in_front_of_head);

            let sock_cut = if lg.front {
                spec.pattern.sock_height_front
            } else {
                spec.pattern.sock_height_back
            };
            let gh = project(lg.hip);
            let gf = project(lg.foot);
            let (leg_grad, paw_col) = if is_colorpoint {
                let cut = (1.0 - sock_cut).clamp(0.18, 0.85);
                (
                    lin_paint((gh.x, gh.y), (gf.x, gf.y), &[(0.0, p_light, 1.0), (cut, p_light, 1.0), (1.0, acc, 1.0)]),
                    acc,
                )
            } else if has_socks && sock_cut > 0.02 {
                let cut = (1.0 - sock_cut).clamp(0.15, 0.88);
                (
                    lin_paint((gh.x, gh.y), (gf.x, gf.y), &[(0.0, prim, 1.0), (cut * 0.85, p_light, 1.0), ((cut + 0.14).min(1.0), sec, 1.0), (1.0, sec, 1.0)]),
                    sec,
                )
            } else {
                (
                    lin_paint((gh.x, gh.y), (gf.x, gf.y), &[(0.0, prim, 1.0), (1.0, p_light, 1.0)]),
                    p_light,
                )
            };

            if paw_ok || foot_ok {
                let (c_a, c_pad) = if line_art {
                    (0.88, if in_front_of_head { 2.3 } else { 1.9 })
                } else if in_front_of_head {
                    (0.42, 1.9)
                } else {
                    (0.32, 1.4)
                };
                if in_front_of_head {
                    cap_to_a(pixmap, k_to_p_72, lg.paw, profile.paw * 1.98 + c_pad, ink, c_a);
                }
                cap_to_a(pixmap, lg.paw, lg.foot, profile.paw * 1.98 + c_pad, ink, c_a);
                if foot_ok {
                    ell_at(pixmap, lg.foot, profile.foot[1] * 1.02 + c_pad * 0.48, profile.foot[0] * 1.10 + c_pad * 0.48, ink, c_a);
                }
            }
            if hip_ok && knee_ok {
                cap_to_p(pixmap, lg.hip, lg.knee, profile.paw * 2.20, &leg_grad);
            }
            if knee_ok && mid_ok {
                cap_to_p(pixmap, lg.knee, lg.paw, profile.paw * 2.00, &leg_grad);
            } else if mid_ok && paw_ok {
                cap_to_p(pixmap, k_to_p_72, lg.paw, profile.paw * 1.94, &leg_grad);
            }
            if paw_ok || foot_ok {
                cap_to_p(pixmap, lg.paw, lg.foot, profile.paw * 1.94, &leg_grad);
                ell_at(pixmap, lg.foot, profile.foot[1], profile.foot[0] * 1.08, paw_col, 1.0);
            }
        };

        // BellyUp upturned tummy patch
        let tummy_w = roll_w * (1.0 - ss(0.05, 0.25, pose.eyes.dizzy));
        if tummy_w > 0.02 {
            let tummy_col = if spec.pattern.belly_light || spec.pattern.kind == PatternKind::Urajiro {
                sec
            } else {
                p_light
            };
            let p_t0 = v_add(rig.pelvis, rig.back, -4.5);
            let p_t1 = v_add(rig.chest, rig.back, -4.5);
            let tum_c = project(v_lerp(p_t0, p_t1, 0.5));
            let tum_p = rad_paint(
                (tum_c.x, tum_c.y),
                24.0,
                &[
                    (0.00, tummy_col, 0.96 * tummy_w),
                    (0.65, tummy_col, 0.72 * tummy_w),
                    (1.00, p_light, 0.0),
                ],
            );
            cap_to_p(pixmap, p_t0, p_t1, 22.0, &tum_p);
        }

        if rolled {
            for &li in &leg_order {
                if !front_legs[li] {
                    draw_leg(pixmap, li, false);
                }
            }
        }

        // Tail styling
        let tip = rig.tail[rig.tail_n];
        if spec.tail.style == TailStyle::Pom && profile.tail_pom_r > 0.0 {
            if vis(tip, PART_TAIL, profile.tail_pom_r * 0.85) {
                let rx = profile.tail_pom_r * 0.96;
                let ry = profile.tail_pom_r * 0.92;
                let qt = project(tip);
                if line_art {
                    ell_at(pixmap, tip, rx + 1.15, ry + 1.15, ink, 0.88);
                }
                let tcol = spec.tail.tip_color.unwrap_or(prim);
                let pom_p = rad_paint(
                    (qt.x - 1.5, qt.y - 2.0),
                    profile.tail_pom_r * 1.25,
                    &[
                        (0.00, brighten(tcol, 0.28), 1.0),
                        (0.55, tcol, 1.0),
                        (1.00, darken(tcol, 0.82), 1.0),
                    ],
                );
                ell_paint(pixmap, tip, rx, ry, &pom_p);
            }
        } else {
            let tail_tip_col = spec.tail.tip_color.or(if is_colorpoint { Some(acc) } else { None });
            if let Some(tc) = tail_tip_col {
                let n = rig.tail_n;
                let start_i = match spec.tail.style {
                    TailStyle::CurledSpitz => n * 3 / 5,
                    TailStyle::PlumeLong => n / 3,
                    _ => n * 2 / 3,
                };
                for i in start_i..n {
                    let p0 = rig.tail[i];
                    let p1 = rig.tail[i + 1];
                    if vis(p0, PART_TAIL, rig.tr(i as f32) + 3.0) || vis(p1, PART_TAIL, rig.tr(i as f32 + 1.0) + 3.0) {
                        let w = rig.tr(i as f32 + 0.5) * 2.15;
                        cap_to_a(pixmap, p0, p1, w, tc, 0.96);
                        // Feathered plush wisps along underside of PlumeLong tails
                        if spec.tail.style == TailStyle::PlumeLong && i + 1 < n {
                            let u = (i - start_i) as f32 / (n - start_i).max(1) as f32;
                            let wisp = (u * std::f32::consts::PI).sin();
                            let drop_p = Vec3::new(p0.x, p0.y - (3.5 + 4.0 * wisp), p0.z);
                            let drop_p1 = Vec3::new(p1.x, p1.y - (3.0 + 3.2 * wisp), p1.z);
                            cap_to_a(pixmap, drop_p, drop_p1, w * 0.72, brighten(tc, 0.14), 0.90);
                        }
                    }
                }
                if vis(tip, PART_TAIL, rig.tr(n as f32) + 3.0) {
                    let r = rig.tr(n as f32) * if spec.tail.style == TailStyle::CurledSpitz { 1.35 } else { 1.15 };
                    ell_at(pixmap, tip, r, r, tc, 1.0);
                }
            } else if spec.tail.style == TailStyle::CurledSpitz && vis(tip, PART_TAIL, 6.0) {
                let qt = project(tip);
                let tail_p = rad_paint(
                    (qt.x - 1.0, qt.y - 1.5),
                    8.5,
                    &[(0.0, p_light, 0.95), (1.0, prim, 0.0)],
                );
                ell_paint(pixmap, tip, 7.2, 7.0, &tail_p);
            }
        }

        // Head dome & facing-away mask
        let face_z = rig.head_z.y * SE + rig.head_z.z * CE;
        let head_x_cam = rig.head_x.y * SE + rig.head_x.z * CE;
        let head_y_cam = rig.head_y.y * SE + rig.head_y.z * CE;
        let away_w = ss(-0.14, -0.42, face_z);
        let qh = project(rig.head);
        let sk_rx = (profile.skull[0] * rig.head_x.x).hypot(profile.skull[2] * rig.head_z.x) * hs * 1.08;
        let sk_ry = profile.skull[1] * hs * 1.06;

        let draw_head_coat = |pixmap: &mut Pixmap| {
            let hd_c = if is_colorpoint { p_light } else { p_dark };
            let hd_hi = if is_colorpoint { brighten(p_light, 0.14) } else { p_light };
            let hd_base = if is_colorpoint { p_light } else { prim };
            let hd_p = rad_paint(
                (qh.x, qh.y - 3.5 * hs),
                sk_rx.max(sk_ry) * 1.15,
                &[
                    (0.00, hd_hi, 1.0),
                    (0.55, hd_base, 1.0),
                    (1.00, hd_c, 1.0),
                ],
            );
            ell_paint(pixmap, rig.hp(0.0, 2.0, 1.0), sk_rx * 1.04, sk_ry * 1.04, &hd_p);

            // Subtle 3D orbital brow-socket shading & snout-bridge contour in Soft3d (adds authentic canine depth)
            if !line_art && spec.species.is_dog() && away_w < 0.80 {
                let fa = (1.0 - away_w) * 0.24;
                for sx in [1.0f32, -1.0f32] {
                    let orb = project(rig.hp(sx * 8.2, 4.4, 12.6));
                    let op = rad_paint((orb.x, orb.y), 6.2 * hs, &[(0.0, p_dark, fa), (1.0, p_dark, 0.0)]);
                    ell_paint(pixmap, rig.hp(sx * 8.2, 4.4, 12.6), 5.6 * hs, 4.6 * hs, &op);
                }
            }

            // Face mask templates
            if away_w < 0.85 {
                let fa = 1.0 - away_w;
                match spec.pattern.face_mask {
                    FaceMask::None => {}
                    FaceMask::EyeMask => {
                        let em = project(rig.hp(0.0, 4.5, 11.0));
                        let em_p = rad_paint(
                            (em.x, em.y),
                            16.0 * hs,
                            &[(0.0, acc, 0.78 * fa), (0.65, acc, 0.36 * fa), (1.0, prim, 0.0)],
                        );
                        ell_paint(pixmap, rig.hp(0.0, 4.5, 11.0), 15.5 * hs, 9.5 * hs, &em_p);
                    }
                    FaceMask::MuzzleCheeks => {
                        for sx in [1.0f32, -1.0f32] {
                            let ch_p = project(rig.hp(sx * 9.2, -3.4, 12.6));
                            let cheek_grad = rad_paint(
                                (ch_p.x, ch_p.y),
                                10.5 * hs,
                                &[(0.0, sec, 0.96 * fa), (0.72, sec, 0.72 * fa), (1.0, prim, 0.0)],
                            );
                            ell_paint(pixmap, rig.hp(sx * 9.2, -3.4, 12.6), 9.6 * hs, 8.0 * hs, &cheek_grad);
                        }
                    }
                    FaceMask::TuxedoBlaze => {
                        let bl = project(rig.hp(0.0, 3.0, 15.5));
                        let bl_p = rad_paint(
                            (bl.x, bl.y),
                            9.5 * hs,
                            &[(0.0, sec, 0.96 * fa), (0.75, sec, 0.78 * fa), (1.0, sec, 0.0)],
                        );
                        ell_paint(pixmap, rig.hp(0.0, 3.0, 15.5), 4.8 * hs, 11.0 * hs, &bl_p);
                    }
                    FaceMask::ColorpointMask => {
                        let cm = project(rig.hp(0.0, 0.8, 16.5));
                        let cm_p = rad_paint(
                            (cm.x, cm.y),
                            15.5 * hs,
                            &[(0.0, acc, 0.95 * fa), (0.62, acc, 0.68 * fa), (1.0, p_light, 0.0)],
                        );
                        ell_paint(pixmap, rig.hp(0.0, 0.8, 16.5), 14.8 * hs, 11.6 * hs, &cm_p);
                    }
                    FaceMask::HalfFaceLeft | FaceMask::HalfFaceRight => {
                        let side = if spec.pattern.face_mask == FaceMask::HalfFaceLeft { 1.0 } else { -1.0 };
                        let hc = project(rig.hp(side * 8.0, 4.0, 10.0));
                        let hp_p = rad_paint(
                            (hc.x, hc.y),
                            14.0 * hs,
                            &[(0.0, acc, 0.94 * fa), (0.68, acc, 0.64 * fa), (1.0, prim, 0.0)],
                        );
                        ell_paint(pixmap, rig.hp(side * 8.0, 4.0, 10.0), 12.6 * hs, 13.8 * hs, &hp_p);
                    }
                }
            }

            // Custom 3D Head spots (only visible on camera-facing side of skull)
            for sp in &spec.pattern.spots {
                if sp.region != SpotRegion::Head {
                    continue;
                }
                let p_local = rig.hp(
                    sp.pos[0] * profile.skull[0],
                    sp.pos[1] * profile.skull[1],
                    sp.pos[2] * profile.skull[2],
                );
                let nrm_cam = head_x_cam * sp.pos[0] + head_y_cam * sp.pos[1] + face_z * sp.pos[2];
                let vis_a = ss(-0.18, 0.16, nrm_cam);
                if vis_a <= 0.02 {
                    continue;
                }
                let r = sp.radius * profile.skull[0] * hs;
                let qs = project(p_local);
                let sp_p = rad_paint(
                    (qs.x, qs.y),
                    r,
                    &[
                        (0.0, sp.color, vis_a),
                        ((1.0 - sp.softness).clamp(0.15, 0.90), sp.color, vis_a * 0.90),
                        (1.0, sp.color, 0.0),
                    ],
                );
                ell_paint(pixmap, p_local, r, r * 0.94, &sp_p);
            }
        };

        // Ear rendering helper
        let draw_ears = |pixmap: &mut Pixmap, foreground_only: bool| {
            let es = spec.ear.scale;
            let esp = spec.ear.spread;
            for (part, side, ep, spot_reg) in [
                (PART_EAR_L, 1.0f32, pose.ear_l, SpotRegion::EarL),
                (PART_EAR_R, -1.0f32, pose.ear_r, SpotRegion::EarR),
            ] {
                let ear_front = head_x_cam * side * 0.65 + face_z * 0.55;
                if matches!(spec.ear.style, EarStyle::FloppyLong | EarStyle::FoldedV | EarStyle::FoldedCat)
                    != foreground_only
                {
                    continue;
                }
                let ear_outer_col = spec.ear.tip_color.unwrap_or(if is_colorpoint { acc } else { prim });
                let ear_spot_col = spec
                    .pattern
                    .spots
                    .iter()
                    .find(|s| s.region == spot_reg)
                    .map(|s| s.color);
                let outer_c = ear_spot_col.unwrap_or(ear_outer_col);

                match spec.ear.style {
                    EarStyle::PointedCat | EarStyle::UprightDog | EarStyle::RoundBat => {
                        let base = if part == PART_EAR_L { rig.ear_l_base } else { rig.ear_r_base };
                        let tip_e = if part == PART_EAR_L { rig.ear_l_tip } else { rig.ear_r_tip };
                        if !vis(v_lerp(base, tip_e, 0.45), part, 9.5) {
                            continue;
                        }
                        let is_bat = spec.ear.style == EarStyle::RoundBat;
                        let is_dog_ear = spec.ear.style == EarStyle::UprightDog;
                        let tilt_out = spec.ear.tilt_out;
                        let round = spec.ear.tip_roundness;
                        let qb = project(base);
                        let qt = project(tip_e);
                        // Paint ear outer gradient / darkened ear tip on BOTH front & back views
                        if let Some(tip_c) = spec.ear.tip_color {
                            let grad = lin_paint(
                                (qb.x, qb.y),
                                (qt.x, qt.y),
                                &[(0.0, outer_c, 0.0), (0.36, prim, 0.35), (0.68, tip_c, 0.95), (1.0, darken(tip_c, 0.85), 1.0)],
                            );
                            cap_to_p(pixmap, v_lerp(base, tip_e, 0.18), tip_e, if is_bat { 22.0 * es } else { 16.0 * es }, &grad);
                        } else if ear_spot_col.is_some() || is_colorpoint {
                            let grad = lin_paint((qb.x, qb.y), (qt.x, qt.y), &[(0.0, outer_c, 1.0), (1.0, darken(outer_c, 0.88), 1.0)]);
                            cap_to_p(pixmap, base, tip_e, if is_bat { 22.0 * es } else { 16.0 * es }, &grad);
                        }
                        // Inner ear cup aligned accurately with anatomical ear parameters
                        if let Some(in_col) = spec.ear.inner_color {
                            let in_a = ss(0.06, 0.38, face_z);
                            if in_a > 0.04 {
                                let (p_in, p_out, p_tip, c_l, c_r) = if is_bat {
                                    let pi = project(rig.hp(side * 10.2 * esp, 14.8, 2.8));
                                    let po = project(rig.hp(side * 19.6 * esp, 15.6, 2.0));
                                    let pt = project(rig.hp(side * (15.8 + tilt_out * 8.0) * esp, 12.2 + 11.4 * es, 1.8));
                                    (
                                        pi, po, pt,
                                        ((pi.x + pt.x) * 0.5 - side * 5.0, (pi.y + pt.y) * 0.5 - 3.8),
                                        ((po.x + pt.x) * 0.5 + side * 5.0, (po.y + pt.y) * 0.5 - 3.8),
                                    )
                                } else if is_dog_ear {
                                    let h_len = 22.0 * es * (1.0 - tilt_out * 0.22);
                                    let pi = project(rig.hp(side * 8.6 * esp, 16.8, 2.8));
                                    let po = project(rig.hp(side * (16.4 + tilt_out * 6.0) * esp, 16.0, 1.8));
                                    let pt = project(rig.hp(side * (11.2 + tilt_out * 21.0) * esp, 14.0 + h_len * 0.86, 1.6));
                                    let bulge = mix(0.4, 3.6, round);
                                    (
                                        pi, po, pt,
                                        ((pi.x + pt.x) * 0.5 - side * bulge, (pi.y + pt.y) * 0.5 - bulge * 0.6),
                                        ((po.x + pt.x) * 0.5 + side * bulge, (po.y + pt.y) * 0.5 - bulge * 0.6),
                                    )
                                } else {
                                    let pi = project(rig.hp(side * 10.6 * esp, 18.8, 3.4));
                                    let po = project(rig.hp(side * 18.0 * esp, 17.2, 1.8));
                                    let pt = project(rig.hp(side * 14.4 * esp, 13.0 + (32.2 - 13.0) * es, 1.8));
                                    (
                                        pi, po, pt,
                                        ((pi.x + pt.x) * 0.5, (pi.y + pt.y) * 0.5),
                                        ((po.x + pt.x) * 0.5, (po.y + pt.y) * 0.5),
                                    )
                                };
                                let mut ib = PathBuilder::new();
                                ib.move_to(p_in.x, p_in.y);
                                ib.quad_to(c_l.0, c_l.1, p_tip.x, p_tip.y);
                                ib.quad_to(c_r.0, c_r.1, p_out.x, p_out.y);
                                ib.close();
                                if let Some(ip) = ib.finish() {
                                    let grad = lin_paint(
                                        ((p_in.x + p_out.x) * 0.5, (p_in.y + p_out.y) * 0.5),
                                        (p_tip.x, p_tip.y),
                                        &[
                                            (0.0, brighten(in_col, 0.24), in_a * 0.94),
                                            (0.65, in_col, in_a * 0.90),
                                            (1.0, darken(in_col, 0.88), in_a * 0.82),
                                        ],
                                    );
                                    pixmap.fill_path(&ip, &grad, FillRule::Winding, xf, Some(mask));
                                    if line_art {
                                        pixmap.stroke_path(&ip, &solid_paint(ink, 0.55 * in_a), &round_stroke(0.95), xf, Some(mask));
                                    }
                                }
                                // Soft white ear-furnishing tufts for longhair cats (e.g. Ragdoll)
                                if spec.ear.ear_tufts {
                                    let tuft_col = sec;
                                    for (dy, dx_tip, dy_tip) in [(0.0f32, 3.8f32, 2.2f32), (1.8, 4.6, 3.4), (3.4, 3.2, 4.4)] {
                                        let mut tb = PathBuilder::new();
                                        tb.move_to(p_in.x + side * 0.8, p_in.y - dy);
                                        tb.line_to(p_in.x + side * dx_tip, p_in.y - dy_tip);
                                        if let Some(tp) = tb.finish() {
                                            pixmap.stroke_path(&tp, &solid_paint(tuft_col, in_a * 0.92), &round_stroke(1.8 * hs), xf, Some(mask));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    EarStyle::FloppyLong => {
                        let swing = (ep.splay * 1.5 + ep.pitch * 1.0).clamp(-1.5, 2.5);
                        let mut pts = Vec::with_capacity(8);
                        let mut ws = Vec::with_capacity(8);
                        let mut any_vis = false;
                        for i in 0..8 {
                            let t = i as f32 / 7.0;
                            let (lx, ly, lz, w_curve) = if t <= 0.28 {
                                let u = t / 0.28;
                                (
                                    side * mix(13.2, 18.2, u) * esp,
                                    mix(12.0, 11.2, u),
                                    mix(-2.2, -2.4, u),
                                    mix(4.2, 5.2, u),
                                )
                            } else {
                                let u = (t - 0.28) / 0.72;
                                let lobe = (u * std::f32::consts::PI).sin().max(0.0).powf(0.6);
                                (
                                    side * mix(18.2, 17.6 + swing * 0.4, u) * esp,
                                    mix(11.2, 11.2 - 16.2 * es + swing * 0.4, u),
                                    mix(-2.4, -0.2, u),
                                    mix(5.2, 4.4, u) + 1.2 * lobe,
                                )
                            };
                            let p = rig.hp(lx, ly, lz);
                            if vis(p, part, 6.5) {
                                any_vis = true;
                            }
                            let qp = project(p);
                            pts.push((qp.x, qp.y));
                            ws.push(w_curve * es * hs);
                        }
                        if !any_vis {
                            continue;
                        }
                        let mut le = Vec::with_capacity(8);
                        let mut re = Vec::with_capacity(8);
                        for i in 0..8usize {
                            let (ax, ay) = pts[i.saturating_sub(1)];
                            let (bx, by) = pts[(i + 1).min(7)];
                            let (dx, dy) = (bx - ax, by - ay);
                            let dl = dx.hypot(dy).max(1e-3);
                            let (nx, ny) = (-dy / dl, dx / dl);
                            le.push((pts[i].0 + nx * ws[i], pts[i].1 + ny * ws[i]));
                            re.push((pts[i].0 - nx * ws[i], pts[i].1 - ny * ws[i]));
                        }
                        let mut poly = le.clone();
                        for p in re.iter().rev() {
                            poly.push(*p);
                        }
                        let mut pb = PathBuilder::new();
                        let n = poly.len();
                        pb.move_to(0.5 * (poly[n - 1].0 + poly[0].0), 0.5 * (poly[n - 1].1 + poly[0].1));
                        for i in 0..n {
                            let cur = poly[i];
                            let nxt = poly[(i + 1) % n];
                            pb.quad_to(cur.0, cur.1, 0.5 * (cur.0 + nxt.0), 0.5 * (cur.1 + nxt.1));
                        }
                        pb.close();
                        if let Some(ep_path) = pb.finish() {
                            let flap_c = spec.ear.tip_color.unwrap_or(darken(outer_c, 0.88));
                            let grad = lin_paint(
                                pts[0],
                                pts[7],
                                &[
                                    (0.0, brighten(outer_c, 0.14), 0.96),
                                    (0.32, outer_c, 0.98),
                                    (1.0, flap_c, 1.0),
                                ],
                            );
                            pixmap.fill_path(&ep_path, &grad, FillRule::Winding, xf, Some(mask));
                            // Soft hinge highlight at the high fold crease + delicate lower drop seam
                            if !line_art {
                                let mut hb = PathBuilder::new();
                                hb.move_to(pts[0].0, pts[0].1);
                                hb.line_to(pts[2].0, pts[2].1);
                                if let Some(hp) = hb.finish() {
                                    pixmap.stroke_path(&hp, &solid_paint(brighten(outer_c, 0.28), 0.35), &round_stroke(2.4 * hs), xf, Some(mask));
                                }
                            }
                            let mut seam_pb = PathBuilder::new();
                            let drop_pts = &re[2..];
                            if drop_pts.len() >= 2 {
                                seam_pb.move_to(drop_pts[0].0, drop_pts[0].1);
                                for &(sx, sy) in &drop_pts[1..] {
                                    seam_pb.line_to(sx, sy);
                                }
                            }
                            if let Some(sp) = seam_pb.finish() {
                                let seam_a = ss(-0.18, 0.30, ear_front) * if line_art { 0.72 } else { 0.36 };
                                if seam_a > 0.03 {
                                    pixmap.stroke_path(
                                        &sp,
                                        &solid_paint(ink, seam_a),
                                        &round_stroke(if line_art { 1.2 * hs } else { 1.0 * hs }),
                                        xf,
                                        Some(mask),
                                    );
                                }
                            }
                        }
                    }
                    EarStyle::FoldedV => {
                        let lift = (ep.pitch * 1.45 + ep.splay * 0.40).clamp(-0.18, 1.15);
                        let p_in = rig.hp(side * 10.4 * esp, 18.0 + lift * 1.4, 2.2);
                        let p_out = rig.hp(side * 20.2 * esp, 14.6 + lift * 1.6, -1.8);
                        let p_tip = rig.hp(side * (14.2 + lift * 3.0) * esp, 12.2 + lift * 3.4, 7.6 + lift * 1.6);
                        let flap_a = ss(-0.14, 0.22, face_z * 0.68 + head_x_cam * side * 0.73) * ss(-0.28, 0.05, face_z);
                        if flap_a > 0.02 && vis(p_tip, part, 5.5) {
                            let qi = project(p_in);
                            let qo = project(p_out);
                            let qt = project(p_tip);
                            let mut vb = PathBuilder::new();
                            vb.move_to(qi.x, qi.y);
                            vb.line_to(qt.x, qt.y);
                            vb.line_to(qo.x, qo.y);
                            if let Some(vp) = vb.finish() {
                                pixmap.stroke_path(
                                    &vp,
                                    &solid_paint(ink, (if line_art { 0.92 } else { 0.68 }) * flap_a),
                                    &round_stroke(if line_art { 1.5 * hs } else { 1.2 * hs }),
                                    xf,
                                    Some(mask),
                                );
                            }
                        }
                    }
                    EarStyle::FoldedCat => {
                        let p0 = rig.hp(side * 11.4 * esp, 16.0, 0.8);
                        let p1 = rig.hp(side * 16.6 * esp, 11.6, 5.4);
                        if vis(p1, part, 6.0) {
                            let q0 = project(p0);
                            let q1 = project(p1);
                            let mut fb = PathBuilder::new();
                            fb.move_to(q0.x, q0.y);
                            fb.line_to(q1.x, q1.y);
                            if let Some(fp) = fb.finish() {
                                pixmap.stroke_path(&fp, &solid_paint(ink, if line_art { 0.86 } else { 0.55 }), &round_stroke(1.4 * hs), xf, Some(mask));
                            }
                        }
                    }
                }
            }
        };

        let draw_muzzle = |pixmap: &mut Pixmap| {
            if face_z <= -0.82 {
                return;
            }
            if spec.muzzle.style == MuzzleStyle::CatShort {
                return;
            }
            let m_vis = vis_body(rig.hp(0.0, -5.0, 22.0), 10.0) || vis_body(rig.hp(0.0, -5.0, 17.0), 9.0);
            if !m_vis {
                return;
            }
            let mcol = spec.muzzle.color;
            let mz = spec.muzzle.length.max(0.2);
            match spec.muzzle.style {
                MuzzleStyle::CatShort => {}
                MuzzleStyle::DogMedium => {
                    let mc = project(rig.hp(0.0, -5.0, 19.2 * mz.min(1.15)));
                    let mp = rad_paint(
                        (mc.x, mc.y - 1.5 * hs),
                        12.8 * hs,
                        &[
                            (0.0, brighten(mcol, 0.12), 1.0),
                            (0.72, mcol, 1.0),
                            (1.0, darken(mcol, 0.90), 1.0),
                        ],
                    );
                    if line_art {
                        let ip = solid_paint(ink, 0.72);
                        cap_to_p(pixmap, rig.hp(0.0, -5.2, 13.0), rig.hp(0.0, -4.8, 19.5 + 3.2 * mz), 11.4 * hs, &ip);
                        for sx in [1.0f32, -1.0f32] {
                            ell_paint(pixmap, rig.hp(sx * 4.8, -6.2, 16.5 + 1.5 * mz), 6.2 * hs, 5.2 * hs, &ip);
                        }
                    }
                    cap_to_p(pixmap, rig.hp(0.0, -5.2, 13.0), rig.hp(0.0, -4.8, 19.5 + 3.2 * mz), 9.4 * hs, &mp);
                    for sx in [1.0f32, -1.0f32] {
                        ell_paint(pixmap, rig.hp(sx * 4.8, -6.2, 16.5 + 1.5 * mz), 5.2 * hs, 4.2 * hs, &mp);
                    }
                    if let Some(bc) = spec.muzzle.bridge_color {
                        if away_w < 0.95 {
                            cap_to_a(pixmap, rig.hp(0.0, 0.8, 13.5), rig.hp(0.0, -0.4, 21.0 + 2.2 * mz), 5.2 * hs, bc, 0.84 * (1.0 - away_w));
                        }
                    }
                }
                MuzzleStyle::DogFluffyRound => {
                    let mc = project(rig.hp(0.0, -5.2, 18.2));
                    let mp = rad_paint(
                        (mc.x, mc.y - 1.5 * hs),
                        14.0 * hs,
                        &[
                            (0.0, brighten(mcol, 0.10), 1.0),
                            (0.75, mcol, 1.0),
                            (1.0, darken(mcol, 0.92), 1.0),
                        ],
                    );
                    if line_art {
                        let ip = solid_paint(ink, 0.58);
                        ell_paint(pixmap, rig.hp(0.0, -5.6, 17.5 + 1.2 * mz), 9.6 * hs, 7.2 * hs, &ip);
                    }
                    ell_paint(pixmap, rig.hp(0.0, -5.6, 17.5 + 1.2 * mz), 8.2 * hs, 6.0 * hs, &mp);
                }
                MuzzleStyle::BoxyBeard => {
                    let bc = project(rig.hp(0.0, -6.2, 22.8));
                    let bp = rad_paint(
                        (bc.x, bc.y - 1.5 * hs),
                        19.5 * hs,
                        &[(0.0, brighten(mcol, 0.10), 1.0), (0.65, mcol, 1.0), (1.0, darken(mcol, 0.89), 1.0)],
                    );
                    if line_art {
                        let ip = solid_paint(ink, 0.82);
                        cap_to_p(pixmap, rig.hp(0.0, -5.4, 14.8), rig.hp(0.0, -5.2, 24.8), 12.8 * hs, &ip);
                        cap_to_p(pixmap, rig.hp(0.0, -11.6, 8.6), rig.hp(0.0, -11.2, 24.4), 13.6 * hs, &ip);
                        for sx in [1.0f32, -1.0f32] {
                            ell_paint(pixmap, rig.hp(sx * 6.2, -6.2, 21.4), 7.7 * hs, 6.5 * hs, &ip);
                        }
                    }
                    cap_to_p(pixmap, rig.hp(0.0, -5.4, 14.8), rig.hp(0.0, -5.2, 24.8), 10.6 * hs, &bp);
                    cap_to_p(pixmap, rig.hp(0.0, -11.6, 8.6), rig.hp(0.0, -11.2, 24.4), 11.4 * hs, &bp);
                    for sx in [1.0f32, -1.0f32] {
                        ell_paint(pixmap, rig.hp(sx * 6.2, -6.2, 21.4), 6.6 * hs, 5.4 * hs, &bp);
                    }
                    if let Some(brc) = spec.muzzle.bridge_color {
                        if away_w < 0.95 {
                            cap_to_a(pixmap, rig.hp(0.0, 1.0, 13.5), rig.hp(0.0, 0.2, 25.2), 6.8 * hs, brc, 0.88 * (1.0 - away_w));
                        }
                    }
                }
                MuzzleStyle::FlatSnub => {
                    let mc = project(rig.hp(0.0, -5.6, 13.6));
                    let mp = rad_paint(
                        (mc.x, mc.y - 1.0 * hs),
                        12.0 * hs,
                        &[
                            (0.0, brighten(mcol, 0.14), 1.0),
                            (0.70, mcol, 1.0),
                            (1.0, darken(mcol, 0.86), 1.0),
                        ],
                    );
                    if line_art {
                        let ip = solid_paint(ink, 0.72);
                        ell_paint(pixmap, rig.hp(0.0, -5.8, 12.8 + 0.6 * mz), 10.2 * hs * spec.muzzle.snout_width, 6.8 * hs * spec.muzzle.snout_height, &ip);
                    }
                    ell_paint(pixmap, rig.hp(0.0, -5.8, 12.8 + 0.6 * mz), 9.0 * hs * spec.muzzle.snout_width, 5.8 * hs * spec.muzzle.snout_height, &mp);
                }
            }
        };

        // Layer ordering: when facing away, draw muzzle behind the opaque back of head
        draw_ears(pixmap, false);
        if away_w > 0.02 {
            draw_muzzle(pixmap);
            let back_col = if is_colorpoint { p_light } else { prim };
            cap_to_a(pixmap, rig.neck, rig.head, 18.5 * hs, back_col, away_w);
            draw_head_coat(pixmap);
        } else {
            draw_head_coat(pixmap);
            draw_muzzle(pixmap);
        }
        draw_ears(pixmap, true);

        // Eyebrows (BeanDots / BushyBar) with depth-fade visibility gating so zero 3/4 flicker
        if spec.face.eyebrows != BrowStyle::None && face_z > -0.45 && vis_body(rig.hp(0.0, 6.0, 14.0), 6.0) {
            for sx in [1.0f32, -1.0f32] {
                let brow_f = head_x_cam * sx * 0.38 + head_y_cam * 0.34 + face_z * 0.86;
                if brow_f <= -0.04 {
                    continue;
                }
                let q_brow = project(rig.hp(sx * 7.6, 10.6, 13.4));
                let occ_b = self.depth_at(q_brow.x, q_brow.y, !(1u32 << (PART_BODY as u32)));
                let depth_fade = ss(-1.5, 4.5, q_brow.depth - occ_b + 5.5);
                let brow_a = ss(-0.04, 0.24, brow_f) * depth_fade;
                if brow_a <= 0.02 {
                    continue;
                }
                match spec.face.eyebrows {
                    BrowStyle::None => {}
                    BrowStyle::BeanDots => {
                        ell_at(pixmap, rig.hp(sx * 7.6, 10.4, 13.6), 2.8 * hs, 2.0 * hs, spec.face.brow_color, brow_a * 0.96);
                    }
                    BrowStyle::BushyBar => {
                        let p0 = project(rig.hp(sx * 5.2, 9.6, 14.6));
                        let pm = project(rig.hp(sx * 8.0, 10.7, 13.8));
                        let p1 = project(rig.hp(sx * 10.6, 9.7, 12.6));
                        let mut bb = PathBuilder::new();
                        bb.move_to(p0.x, p0.y);
                        bb.quad_to(pm.x, pm.y, p1.x, p1.y);
                        if let Some(bp) = bb.finish() {
                            if line_art {
                                pixmap.stroke_path(&bp, &solid_paint(spec.face.brow_color, brow_a), &round_stroke(2.7 * hs), xf, Some(mask));
                            } else {
                                pixmap.stroke_path(&bp, &solid_paint(spec.face.brow_color, brow_a * 0.45), &round_stroke(3.6 * hs), xf, Some(mask));
                                pixmap.stroke_path(&bp, &solid_paint(spec.face.brow_color, brow_a * 0.85), &round_stroke(2.2 * hs), xf, Some(mask));
                            }
                        }
                    }
                }
            }
        }

        // Foreground legs painted over muzzle when lifted
        for &li in &leg_order {
            if front_legs[li] {
                draw_leg(pixmap, li, true);
            }
        }
    }

    /// True 16-point 3D tilted neck collar ring + front chest ornament (Bandana / BowTie / Bell),
    /// back-face culled per segment (zero C-hook at -90°!), clipped to fur mask, and occluded under lowered head.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_modular_accessory(
        &self,
        pixmap: &mut Pixmap,
        rig: &SolvedRig,
        pose: &PetPose,
        spec: &PetSpec,
        profile: &PetProfile,
        xf: Transform,
        mask: &Mask,
    ) {
        let Some(ref acc_spec) = spec.accessory else {
            return;
        };
        if pose.root.roll.abs() > 1.2 {
            return;
        }
        let g_low = (1.0 - ss(15.5, 22.5, rig.pelvis.y - pose.root.y))
            * (1.0 - ss(0.2, 0.6, pose.root.roll.abs()));
        let chest_low = 1.0 - ss(13.5, 19.5, rig.chest.y - pose.root.y);
        let stretch_low = 1.0 - ss(15.0, 21.5, rig.chest.y - pose.root.y);
        if (g_low > 0.45 && chest_low > 0.35) || stretch_low > 0.85 {
            return;
        }
        let line_art = self.style == RenderStyle::LineArt;
        let ink = spec.palette.ink;
        let hs = profile.head_scale;
        let fwd = rig.frame.dir(Vec3::new(0.0, 0.0, 1.0));
        let side_ax = rig.frame.dir(Vec3::new(1.0, 0.0, 0.0));
        let down_ax = rig.frame.dir(Vec3::new(0.0, -1.0, 0.0));
        let chest_cam = fwd.y * SE + fwd.z * CE;

        let neck_c = v_lerp(rig.chest, rig.neck, 0.30);
        let rx_n = 10.6 * spec.rig.chest_width.max(0.9);
        let rz_n = 9.8;
        let tilt_y = 3.2; // ring dips lower in front over the chest
        const SEG: usize = 16;
        let mut pts3 = [Vec3::new(0.0, 0.0, 0.0); SEG];
        let mut nrms = [Vec3::new(0.0, 0.0, 0.0); SEG];
        let mut pts2 = [Pt2d { x: 0.0, y: 0.0, depth: 0.0 }; SEG];
        for k in 0..SEG {
            let ang = k as f32 / SEG as f32 * TAU;
            let (sa, ca) = ang.sin_cos();
            let off_s = side_ax.x * sa * rx_n;
            let off_sy = side_ax.y * sa * rx_n;
            let off_sz = side_ax.z * sa * rx_n;
            let p = Vec3::new(
                neck_c.x + off_s + fwd.x * ca * rz_n + down_ax.x * ca * tilt_y,
                neck_c.y + off_sy + fwd.y * ca * rz_n + down_ax.y * ca * tilt_y,
                neck_c.z + off_sz + fwd.z * ca * rz_n + down_ax.z * ca * tilt_y,
            );
            let nrm = Vec3::new(
                side_ax.x * sa + fwd.x * ca,
                side_ax.y * sa + fwd.y * ca,
                side_ax.z * sa + fwd.z * ca,
            );
            pts3[k] = p;
            nrms[k] = nrm;
            pts2[k] = project(p);
        }

        // Front-facing segments pass: ink understroke then collar color fill (smoothly culled on back & under skull)
        let base_a = (1.0 - g_low * chest_low) * (1.0 - stretch_low * 0.92);
        let mut draw_ring_pass = |col: [u8; 3], w: f32, alpha_mul: f32| {
            for k in 0..SEG {
                let k2 = (k + 1) % SEG;
                let nx = 0.5 * (nrms[k].x + nrms[k2].x);
                let ny = 0.5 * (nrms[k].y + nrms[k2].y);
                let nz = 0.5 * (nrms[k].z + nrms[k2].z);
                let _ = nx;
                let n_cam = ny * SE + nz * CE;
                if n_cam < -0.15 {
                    continue;
                }
                let q0 = pts2[k];
                let q1 = pts2[k2];
                let mid_x = 0.5 * (q0.x + q1.x);
                let mid_y = 0.5 * (q0.y + q1.y);
                let mid_d = 0.5 * (q0.depth + q1.depth);
                let skull_d = self.depth_at(mid_x, mid_y, !(1u32 << (PART_SKULL_U8 as u32)));
                let clear = 1.0 - ss(-3.5, 2.5, skull_d - mid_d);
                let seg_a = ss(-0.15, 0.22, n_cam) * clear * base_a * alpha_mul;
                if seg_a <= 0.05 {
                    continue;
                }
                let mut sb = PathBuilder::new();
                sb.move_to(q0.x, q0.y);
                sb.line_to(q1.x, q1.y);
                if let Some(sp) = sb.finish() {
                    pixmap.stroke_path(&sp, &solid_paint(col, seg_a), &round_stroke(w), xf, Some(mask));
                }
            }
        };
        draw_ring_pass(ink, if line_art { 5.8 * hs } else { 5.0 * hs }, if line_art { 0.92 } else { 0.36 });
        draw_ring_pass(acc_spec.color, 3.6 * hs, 0.99);

        // Front chest ornament (Bandana / BowTie / Bell) anchored at ang = 0
        let p_c = pts2[0];
        let skull_d_top = self.depth_at(p_c.x, p_c.y - 3.5 * hs, !(1u32 << (PART_SKULL_U8 as u32)));
        let head_clear = 1.0 - ss(-4.5, 2.0, skull_d_top.max(self.depth_at(p_c.x, p_c.y, !(1u32 << (PART_SKULL_U8 as u32)))) - p_c.depth);
        if chest_cam > -0.10 && head_clear > 0.05 {
            let ornament_a = ss(-0.10, 0.18, chest_cam) * head_clear * base_a;
            if ornament_a <= 0.05 {
                return;
            }
            if chest_cam > 0.02 {
                match acc_spec.kind {
                    AccessoryKind::Collar => {}
                    AccessoryKind::Bandana => {
                        let tip_b = project(v_add(v_add(neck_c, fwd, rz_n + 1.0), down_ax, 13.8));
                        let p_bl = pts2[1];
                        let p_br = pts2[SEG - 1];
                        let mut bb = PathBuilder::new();
                        bb.move_to(p_bl.x, p_bl.y);
                        bb.line_to(p_br.x, p_br.y);
                        bb.line_to(tip_b.x, tip_b.y);
                        bb.close();
                        if let Some(bp) = bb.finish() {
                            pixmap.fill_path(&bp, &solid_paint(acc_spec.color, ornament_a), FillRule::Winding, xf, Some(mask));
                            pixmap.stroke_path(
                                &bp,
                                &solid_paint(ink, (if line_art { 0.90 } else { 0.40 }) * ornament_a),
                                &round_stroke(if line_art { 1.3 * hs } else { 0.9 * hs }),
                                xf,
                                Some(mask),
                            );
                        }
                    }
                    AccessoryKind::BowTie => {
                        let bw = 7.0 * hs;
                        let bh = 3.8 * hs;
                        let mut wb = PathBuilder::new();
                        wb.move_to(p_c.x, p_c.y);
                        wb.line_to(p_c.x - bw, p_c.y - bh);
                        wb.line_to(p_c.x - bw, p_c.y + bh);
                        wb.close();
                        wb.move_to(p_c.x, p_c.y);
                        wb.line_to(p_c.x + bw, p_c.y - bh);
                        wb.line_to(p_c.x + bw, p_c.y + bh);
                        wb.close();
                        if let Some(wp) = wb.finish() {
                            pixmap.fill_path(&wp, &solid_paint(acc_spec.color, ornament_a), FillRule::Winding, xf, Some(mask));
                            pixmap.stroke_path(
                                &wp,
                                &solid_paint(ink, (if line_art { 0.92 } else { 0.45 }) * ornament_a),
                                &round_stroke(if line_art { 1.3 * hs } else { 0.9 * hs }),
                                xf,
                                Some(mask),
                            );
                        }
                        let mut kb = PathBuilder::new();
                        kb.push_circle(p_c.x, p_c.y, 2.3 * hs);
                        if let Some(kp) = kb.finish() {
                            pixmap.fill_path(&kp, &solid_paint(darken(acc_spec.color, 0.80), ornament_a), FillRule::Winding, xf, Some(mask));
                            if line_art {
                                pixmap.stroke_path(&kp, &solid_paint(ink, 0.85 * ornament_a), &round_stroke(1.0 * hs), xf, Some(mask));
                            }
                        }
                    }
                }
            }
            if let Some(bell) = acc_spec.bell_color {
                let by = p_c.y + 4.4 * hs;
                let mut bl = PathBuilder::new();
                bl.push_circle(p_c.x, by, 3.5 * hs);
                if let Some(bp) = bl.finish() {
                    pixmap.stroke_path(
                        &bp,
                        &solid_paint(ink, (if line_art { 0.94 } else { 0.48 }) * ornament_a),
                        &round_stroke(if line_art { 2.0 * hs } else { 1.4 * hs }),
                        xf,
                        Some(mask),
                    );
                    pixmap.fill_path(&bp, &solid_paint(bell, ornament_a), FillRule::Winding, xf, Some(mask));
                }
                let mut hl = PathBuilder::new();
                hl.push_circle(p_c.x - 1.0 * hs, by - 1.0 * hs, 1.0 * hs);
                if let Some(hp) = hl.finish() {
                    pixmap.fill_path(&hp, &solid_paint([255, 255, 240], 0.95 * ornament_a), FillRule::Winding, xf, Some(mask));
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_modular_face(
        &self,
        pixmap: &mut Pixmap,
        rig: &SolvedRig,
        pose: &PetPose,
        spec: &PetSpec,
        profile: &PetProfile,
        scale: f32,
        hi: bool,
        xf: Transform,
    ) {
        let line_art = self.style == RenderStyle::LineArt;
        let h_min = 0.95 / scale.max(0.2);
        let open = pose.eyes.open.clamp(0.0, 1.25);
        let happy = clamp01(pose.eyes.happy);
        let dizzy = clamp01(pose.eyes.dizzy);
        let ink = spec.palette.ink;
        let hs = profile.head_scale;
        let mut pts = Vec::with_capacity(48);

        for (side, eye_col) in [(1.0f32, spec.face.eye_left), (-1.0f32, spec.face.eye_right)] {
            let dec = self.decal(
                rig,
                profile,
                side * profile.eye_az + pose.eyes.look_x.clamp(-1.0, 1.0) * 0.09,
                profile.eye_el + pose.eyes.look_y.clamp(-1.0, 1.0) * 0.09,
                0.3,
            );
            let eye_f = dec(0.0, 0.0).f;
            let b = ss(0.08, 0.26, eye_f);
            if b <= 0.0 {
                continue;
            }
            pts.clear();
            let is_line_lid = (happy > 0.82) || (open < 0.22);
            if dizzy > 0.5 {
                let k = if hi { 44 } else { 30 };
                let ph = pose.eyes.phase * side;
                let v = profile.eye_r + 0.5;
                for o in 0..=k {
                    let oa = o as f32 / k as f32;
                    let ta = oa * TAU * 2.15 + ph;
                    let qa = v * (0.06 + 0.94 * oa);
                    pts.push(dec(ta.cos() * qa * side, ta.sin() * qa));
                }
                stroke_decal(pixmap, &pts, false, profile.eye_w * 0.92, h_min, ink, b, xf);
                continue;
            }
            let q = profile.eye_r;
            let m = if hi { 40 } else { 26 };
            let p_cl = open.min(1.0);
            let mut j = if p_cl > 0.12 { mix(0.3, 1.0, (p_cl - 0.12) / 0.88) } else { mix(-0.5, 0.3, p_cl / 0.12) };
            let mut u = mix(-0.5, -1.0, (p_cl / 0.3).min(1.0));
            if open > 1.0 {
                j = open;
                u = -open;
            }
            j = mix(j, 0.62, happy);
            u = mix(u, 0.62, happy);
            if is_line_lid {
                u = j;
            }
            let y_off = mix(mix(1.2, 0.0, p_cl), -2.0, happy);
            let side_widen = if spec.species.is_dog() { mix(1.16, 1.0, ss(0.35, 0.78, eye_f)) } else { 1.0 };
            for k in 0..m {
                let ang = k as f32 / m as f32 * TAU;
                let (sa, ca) = ang.sin_cos();
                let ex = ca * q * mix(1.0, 1.04, happy.max(1.0 - p_cl)) * side_widen;
                let ey = y_off + q * (if sa > 0.0 { j * sa } else { -u * sa });
                pts.push(dec(ex, ey));
            }
            if !is_line_lid {
                let mut pb = PathBuilder::new();
                let mut cnt = 0;
                for pt in &pts {
                    if pt.ok {
                        if cnt == 0 { pb.move_to(pt.u, pt.v); } else { pb.line_to(pt.u, pt.v); }
                        cnt += 1;
                    }
                }
                if cnt > 5 {
                    pb.close();
                    if let Some(fp) = pb.finish() {
                        pixmap.fill_path(&fp, &solid_paint(eye_col, b), FillRule::Winding, xf, None);
                        if let Some(glow) = spec.face.eye_iris_glow {
                            let ic = dec(0.0, -1.4);
                            if ic.ok {
                                let ir = profile.eye_r * 1.08;
                                let glow_p = rad_paint(
                                    (ic.u, ic.v),
                                    ir,
                                    &[
                                        (0.0, glow, b * if line_art { 0.68 } else { 0.76 }),
                                        (0.60, mix_u8(glow, eye_col, 0.5), b * 0.36),
                                        (1.0, eye_col, 0.0),
                                    ],
                                );
                                pixmap.fill_path(&fp, &glow_p, FillRule::Winding, xf, None);
                            }
                        }
                        if spec.face.cat_slit_pupil {
                            let pc = dec(0.0, 0.0);
                            if pc.ok {
                                let mut spb = PathBuilder::new();
                                for k in 0..16 {
                                    let a = k as f32 / 16.0 * TAU;
                                    let dp = dec(a.cos() * q * 0.28, y_off + a.sin() * q * 0.72);
                                    if k == 0 { spb.move_to(dp.u, dp.v); } else { spb.line_to(dp.u, dp.v); }
                                }
                                spb.close();
                                if let Some(sp) = spb.finish() {
                                    pixmap.fill_path(&sp, &solid_paint([18, 16, 18], b * 0.92), FillRule::Winding, xf, None);
                                }
                            }
                        }
                    }
                }
                let y_center = y_off + 0.5 * q * (j + u);
                let eye_ry = (0.5 * q * (j - u)).max(0.0);
                let gl_s = mix(0.76, 1.0, ss(0.32, 0.72, eye_f)) * (eye_ry / q).clamp(0.55, 1.0);
                let gl = dec(-side * 1.15, y_center + (eye_ry * 0.28).min(1.25));
                if gl.ok {
                    let mut gb = PathBuilder::new();
                    gb.push_circle(gl.u, gl.v, 1.45 * gl_s);
                    if let Some(gp) = gb.finish() {
                        pixmap.fill_path(&gp, &solid_paint([255, 255, 255], b * 0.98), FillRule::Winding, xf, None);
                    }
                }
                let g2 = dec(side * 1.1, y_center - (eye_ry * 0.26).min(1.1));
                if g2.ok {
                    let mut g2b = PathBuilder::new();
                    g2b.push_circle(g2.u, g2.v, 0.52 * gl_s);
                    if let Some(g2p) = g2b.finish() {
                        pixmap.fill_path(&g2p, &solid_paint([255, 255, 255], b * 0.88), FillRule::Winding, xf, None);
                    }
                }
            }
            stroke_decal(pixmap, &pts, true, profile.eye_w * mix(1.0, 1.12, happy), h_min, ink, b, xf);

            if spec.face.eyelashes && (!is_line_lid || happy > 0.5) {
                let lash_a = b * ss(0.18, 0.42, eye_f) * 0.88;
                if lash_a > 0.02 {
                    // Sweet gently-upward outer lash curve (never pitches into an angry V-brow during Sploot!)
                    let pa = dec(side * 2.8, 1.4);
                    let pc = dec(side * 4.6, 1.8);
                    let pb = dec(side * 5.6, 2.1);
                    if pa.ok && pb.ok {
                        let mut lb = PathBuilder::new();
                        lb.move_to(pa.u, pa.v);
                        if pc.ok {
                            lb.quad_to(pc.u, pc.v, pb.u, pb.v);
                        } else {
                            lb.line_to(pb.u, pb.v);
                        }
                        if let Some(lp) = lb.finish() {
                            pixmap.stroke_path(&lp, &solid_paint(ink, lash_a), &round_stroke(1.05), xf, None);
                        }
                    }
                }
            }

            if let Some(blush) = spec.face.cheek_blush {
                let bl = dec(side * 2.8, -5.2);
                if bl.ok && eye_f > 0.22 {
                    let ba = ss(0.22, 0.52, eye_f) * 0.58;
                    let bp = rad_paint((bl.u, bl.v), 5.2 * hs, &[(0.0, blush, ba), (1.0, blush, 0.0)]);
                    let mut pbb = PathBuilder::new();
                    pbb.push_circle(bl.u, bl.v, 5.2 * hs);
                    if let Some(pf) = pbb.finish() {
                        pixmap.fill_path(&pf, &bp, FillRule::Winding, xf, None);
                    }
                }
            }
        }

        let face_z = rig.head_z.y * SE + rig.head_z.z * CE;
        let nose_c = spec.muzzle.nose_color;
        let ns = spec.muzzle.nose_scale;
        let m_open = pose.mouth_open.clamp(0.0, 1.15);

        // Open mouth drawn FIRST (below nose) so pink cat nose always stays cleanly above the meow mouth
        if m_open > 0.03 {
            let mouth_el = if spec.species.is_dog() { -0.52 } else { -0.44 };
            let dec = self.decal(rig, profile, 0.0, mouth_el, 0.6);
            let x_a = ss(0.06, 0.24, dec(0.0, 0.0).f);
            if x_a > 0.0 {
                let bw = mix(2.2, if spec.species.is_dog() { 7.0 } else { 4.8 }, m_open.min(1.0).sqrt());
                let bh = (if spec.species.is_dog() { 11.0 } else { 7.8 }) * m_open;
                let mut pb = PathBuilder::new();
                let mut cnt = 0;
                for i in 0..24 {
                    let a = i as f32 / 24.0 * TAU;
                    let dp = dec(a.cos() * bw, 1.2 - 1.2 * m_open + a.sin() * bh * 0.5);
                    if dp.ok {
                        if cnt == 0 { pb.move_to(dp.u, dp.v); } else { pb.line_to(dp.u, dp.v); }
                        cnt += 1;
                    }
                }
                if cnt >= 3 {
                    pb.close();
                    if let Some(fp) = pb.finish() {
                        pixmap.fill_path(&fp, &solid_paint(spec.palette.mouth, x_a), FillRule::Winding, xf, None);
                        // Small pink tongue at the bottom of the open mouth
                        let tc = dec(0.0, 1.2 - 1.2 * m_open - bh * 0.22);
                        if tc.ok {
                            let mut tb = PathBuilder::new();
                            tb.push_circle(tc.u, tc.v, (bw * 0.45).max(1.2));
                            if let Some(tp) = tb.finish() {
                                pixmap.fill_path(&tp, &solid_paint([242, 138, 150], x_a), FillRule::Winding, xf, None);
                            }
                        }
                        pixmap.stroke_path(&fp, &solid_paint(ink, x_a * 0.72), &round_stroke(0.95), xf, None);
                    }
                }
            }
        }

        if spec.muzzle.style == MuzzleStyle::CatShort {
            // Cute cat nose (visible even in -90° side walk!) + `:3` mouth + symmetric whiskers
            if face_z > -0.35 {
                let na = ss(-0.35, -0.02, face_z);
                let top_l = project(rig.hp(-1.8 * ns, -1.8, 18.8));
                let top_r = project(rig.hp(1.8 * ns, -1.8, 18.8));
                let bot = project(rig.hp(0.0, -3.7 * ns, 19.4));
                let mut nb = PathBuilder::new();
                nb.move_to(top_l.x, top_l.y);
                nb.line_to(top_r.x, top_r.y);
                nb.line_to(bot.x, bot.y);
                nb.close();
                if let Some(np) = nb.finish() {
                    pixmap.fill_path(&np, &solid_paint(nose_c, na), FillRule::Winding, xf, None);
                }
                if m_open <= 0.03 && face_z > 0.14 {
                    let ma = ss(0.14, 0.44, face_z);
                    let mc = project(rig.hp(0.0, -5.0, 18.8));
                    let ml = project(rig.hp(3.2, -5.2, 18.0));
                    let mr = project(rig.hp(-3.2, -5.2, 18.0));
                    let mlb = project(rig.hp(1.6, -6.4, 18.4));
                    let mrb = project(rig.hp(-1.6, -6.4, 18.4));
                    let mut mb = PathBuilder::new();
                    mb.move_to(bot.x, bot.y);
                    mb.line_to(mc.x, mc.y);
                    mb.move_to(ml.x, ml.y);
                    mb.quad_to(mlb.x, mlb.y, mc.x, mc.y);
                    mb.quad_to(mrb.x, mrb.y, mr.x, mr.y);
                    if let Some(mp) = mb.finish() {
                        pixmap.stroke_path(&mp, &solid_paint(ink, ma * 0.86), &round_stroke(0.95), xf, None);
                    }
                }
            }
            if spec.muzzle.whiskers && face_z > -0.35 {
                let wa = ss(-0.35, 0.08, face_z) * 0.72;
                let head_x_cam = rig.head_x.y * SE + rig.head_x.z * CE;
                for sx in [1.0f32, -1.0f32] {
                    if head_x_cam * sx + face_z * 0.8 < -0.25 {
                        continue;
                    }
                    for (dy, dz_end, wy) in [(0.0f32, 13.0f32, 0.8f32), (-1.4, 12.2, -0.4), (-2.8, 13.0, -1.9)] {
                        let p0 = project(rig.hp(sx * 9.5, -2.4 + dy, 15.2));
                        let p1 = project(rig.hp(sx * 20.8, -2.4 + dy + wy, dz_end));
                        let mut wb = PathBuilder::new();
                        wb.move_to(p0.x, p0.y);
                        wb.line_to(p1.x, p1.y);
                        if let Some(wp) = wb.finish() {
                            pixmap.stroke_path(&wp, &solid_paint(ink, wa), &round_stroke(0.75), xf, None);
                        }
                    }
                }
            }
        } else {
            // Sculpted 3D dog nose pad (rounded-trapezoid + bilateral nostrils + nose fold + philtrum & ω flews)
            let z_nose = match spec.muzzle.style {
                MuzzleStyle::FlatSnub => 12.8 + 0.4 * spec.muzzle.length,
                MuzzleStyle::DogFluffyRound => 19.6 + 1.4 * spec.muzzle.length,
                MuzzleStyle::DogMedium => 23.0 + 3.2 * spec.muzzle.length,
                _ => 29.0,
            };
            let y_nose = match spec.muzzle.style {
                MuzzleStyle::FlatSnub => -4.0,
                MuzzleStyle::DogFluffyRound => -3.8,
                MuzzleStyle::DogMedium => -3.0,
                _ => -1.4,
            };
            if face_z > -0.35 {
                let na = ss(-0.35, -0.05, face_z);
                // Characteristic Frenchie/Pug curved nasal bridge fold above the snub nose
                if spec.muzzle.nose_fold && face_z > -0.05 {
                    let fa = ss(-0.05, 0.30, face_z);
                    let f0 = project(rig.hp(-6.2 * hs, y_nose + 2.8, z_nose - 0.8));
                    let fm = project(rig.hp(0.0, y_nose + 4.4, z_nose - 0.2));
                    let f1 = project(rig.hp(6.2 * hs, y_nose + 2.8, z_nose - 0.8));
                    let mut fb = PathBuilder::new();
                    fb.move_to(f0.x, f0.y);
                    fb.quad_to(fm.x, fm.y, f1.x, f1.y);
                    if let Some(fp) = fb.finish() {
                        pixmap.stroke_path(&fp, &solid_paint(ink, fa * 0.64), &round_stroke(1.4 * hs), xf, None);
                    }
                }
                let np = project(rig.hp(0.0, y_nose, z_nose));
                let rx = 4.2 * ns * hs;
                let ry = 2.8 * ns * hs;
                // Rounded-trapezoid canine nose leather (broader flat-arched top, gently tapered bottom)
                let mut nb = PathBuilder::new();
                nb.move_to(np.x - rx * 0.68, np.y - ry * 0.86);
                nb.quad_to(np.x, np.y - ry * 1.15, np.x + rx * 0.68, np.y - ry * 0.86);
                nb.quad_to(np.x + rx * 1.08, np.y - ry * 0.15, np.x + rx * 0.56, np.y + ry * 0.68);
                nb.quad_to(np.x, np.y + ry * 1.16, np.x - rx * 0.56, np.y + ry * 0.68);
                nb.quad_to(np.x - rx * 1.08, np.y - ry * 0.15, np.x - rx * 0.68, np.y - ry * 0.86);
                nb.close();
                if let Some(fp) = nb.finish() {
                    pixmap.fill_path(&fp, &solid_paint(nose_c, na), FillRule::Winding, xf, None);
                }
                // Bilateral dark nostril crescents (front/3-4)
                if face_z > 0.12 {
                    let nost_a = ss(0.12, 0.42, face_z) * 0.72;
                    for sx in [-1.0f32, 1.0f32] {
                        let mut nob = PathBuilder::new();
                        nob.push_circle(np.x + sx * rx * 0.36, np.y + ry * 0.14, 0.62 * ns * hs);
                        if let Some(nop) = nob.finish() {
                            pixmap.fill_path(&nop, &solid_paint([8, 6, 8], nost_a), FillRule::Winding, xf, None);
                        }
                    }
                }
                // Soft wet specular highlight on upper bridge of nose
                let mut hb = PathBuilder::new();
                hb.push_circle(np.x - rx * 0.24, np.y - ry * 0.38, 1.0 * ns * hs);
                if let Some(hp) = hb.finish() {
                    pixmap.fill_path(&hp, &solid_paint([255, 248, 242], na * 0.78), FillRule::Winding, xf, None);
                }
                if m_open <= 0.03 && face_z > 0.18 {
                    let ma = ss(0.18, 0.46, face_z);
                    if spec.muzzle.flew_lip {
                        // Sculpted philtrum groove + gentle ω canine upper-lip smile (flews)
                        let p_top = project(rig.hp(0.0, y_nose - 1.8, z_nose - 0.6));
                        let p_mid = project(rig.hp(0.0, y_nose - 4.4, z_nose - 1.2));
                        let p_l = project(rig.hp(4.2 * spec.muzzle.snout_width.min(1.2), y_nose - 4.2, z_nose - 2.2));
                        let p_r = project(rig.hp(-4.2 * spec.muzzle.snout_width.min(1.2), y_nose - 4.2, z_nose - 2.2));
                        let p_lb = project(rig.hp(2.0 * spec.muzzle.snout_width.min(1.2), y_nose - 5.9, z_nose - 1.6));
                        let p_rb = project(rig.hp(-2.0 * spec.muzzle.snout_width.min(1.2), y_nose - 5.9, z_nose - 1.6));
                        let mut mb = PathBuilder::new();
                        mb.move_to(p_top.x, p_top.y);
                        mb.line_to(p_mid.x, p_mid.y);
                        mb.move_to(p_l.x, p_l.y);
                        mb.quad_to(p_lb.x, p_lb.y, p_mid.x, p_mid.y);
                        mb.quad_to(p_rb.x, p_rb.y, p_r.x, p_r.y);
                        if let Some(mp_p) = mb.finish() {
                            pixmap.stroke_path(&mp_p, &solid_paint(ink, ma * 0.88), &round_stroke(1.05 * hs), xf, None);
                        }
                    } else {
                        let mp = project(rig.hp(0.0, y_nose - 5.2, z_nose - 1.6));
                        let ml = project(rig.hp(2.6, y_nose - 5.6, z_nose - 2.0));
                        let mr = project(rig.hp(-2.6, y_nose - 5.6, z_nose - 2.0));
                        let mut mb = PathBuilder::new();
                        mb.move_to(ml.x, ml.y);
                        mb.quad_to(mp.x, mp.y - 0.5, mr.x, mr.y);
                        if let Some(mp_p) = mb.finish() {
                            pixmap.stroke_path(&mp_p, &solid_paint(ink, ma * 0.86), &round_stroke(0.95), xf, None);
                        }
                    }
                }
            }
            let tongue = clamp01(pose.tongue);
            if tongue > 0.05 && m_open <= 0.03 && face_z > -0.35 {
                let ta = ss(-0.35, 0.05, face_z);
                let tp = project(rig.hp(0.0, y_nose - 7.8 - 1.2 * tongue, z_nose - 1.8));
                let mut tb = PathBuilder::new();
                for i in 0..20 {
                    let a = i as f32 / 20.0 * TAU;
                    let px = tp.x + a.cos() * 3.0;
                    let py = tp.y + a.sin() * (3.2 * tongue + 0.9);
                    if i == 0 { tb.move_to(px, py); } else { tb.line_to(px, py); }
                }
                tb.close();
                if let Some(fp) = tb.finish() {
                    pixmap.fill_path(&fp, &solid_paint([238, 128, 146], ta), FillRule::Winding, xf, None);
                }
            }
        }
    }
}

const PART_SKULL_U8: usize = 6;

#[inline]
fn mix_u8(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [
        mix(a[0] as f32, b[0] as f32, t).round() as u8,
        mix(a[1] as f32, b[1] as f32, t).round() as u8,
        mix(a[2] as f32, b[2] as f32, t).round() as u8,
    ]
}

/// Export an 8-column x 2-row dual-style comparison sheet (Row 1 = Soft3d, Row 2 = LineArt) for any PetSpec.
pub fn render_spec_preview(spec: &PetSpec, out_path: &Path) -> Result<(), String> {
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let cw: u32 = 240;
    let ch: u32 = 240;
    let cols: u32 = 8;
    let rows: u32 = 2;
    let div_h: u32 = 4;
    let w = cw * cols;
    let h = ch * rows + div_h;
    let mut sheet = Pixmap::new(w, h).ok_or("failed to allocate spec preview pixmap")?;
    sheet.fill(Color::from_rgba8(0xF4, 0xF1, 0xEA, 0xFF));

    let mut div_pb = PathBuilder::new();
    div_pb.move_to(0.0, ch as f32);
    div_pb.line_to(w as f32, ch as f32);
    div_pb.line_to(w as f32, (ch + div_h) as f32);
    div_pb.line_to(0.0, (ch + div_h) as f32);
    div_pb.close();
    if let Some(dp) = div_pb.finish() {
        sheet.fill_path(&dp, &solid_paint([68, 70, 78], 0.35), FillRule::Winding, Transform::identity(), None);
    }

    let cases: &[(ClipId, f32, f32, bool)] = if spec.species.is_dog() {
        &[
            (ClipId::Idle, 0.0, -35.0 * DEG, false),
            (ClipId::Walk, 0.25, -90.0 * DEG, false),
            (ClipId::Walk, 0.20, -45.0 * DEG, false),
            (ClipId::Sit, 0.0, 0.0 * DEG, false),
            (ClipId::Sploot, 0.25, -35.0 * DEG, true),
            (ClipId::Sleep, 0.25, -55.0 * DEG, false),
            (ClipId::BellyUp, 0.25, -35.0 * DEG, false),
            (ClipId::Idle, 0.0, 145.0 * DEG, false),
        ]
    } else {
        &[
            (ClipId::Idle, 0.0, -35.0 * DEG, false),
            (ClipId::Walk, 0.25, -90.0 * DEG, false),
            (ClipId::Walk, 0.20, -45.0 * DEG, false),
            (ClipId::Sit, 0.0, 0.0 * DEG, false),
            (ClipId::Stretch, 0.45, -45.0 * DEG, false),
            (ClipId::Sleep, 0.25, -55.0 * DEG, false),
            (ClipId::Meow, 0.35, -20.0 * DEG, false),
            (ClipId::Idle, 0.0, 145.0 * DEG, false),
        ]
    };

    let pet = spec.runtime_pet_id();
    let base_scale = 1.88;
    let mut renderer = RigRenderer::new();
    let mut cell = Pixmap::new(cw, ch).ok_or("failed to allocate spec preview cell")?;
    let paint = PixmapPaint::default();

    for (ri, &style) in [RenderStyle::Soft3d, RenderStyle::LineArt].iter().enumerate() {
        renderer.set_style(style);
        let y0 = if ri == 0 { 0i32 } else { (ch + div_h) as i32 };
        for (ci, &(clip, phase, yaw, sploot_pant)) in cases.iter().enumerate() {
            cell.fill(Color::from_rgba8(0xF4, 0xF1, 0xEA, 0xFF));
            let mut pose = crate::pose::sample_clip_for(pet, clip, phase, yaw);
            pose.root.yaw += yaw;
            if sploot_pant {
                pose.tongue = 0.9;
                pose.mouth_open = 0.0;
                pose.eyes.open = 0.72;
                pose.eyes.happy = 0.35;
                pose.fx.zzz = 0.0;
            }
            if clip == ClipId::Sleep {
                pose.fx.zzz = 0.0;
            }
            let (scale, oy) = match clip {
                ClipId::BellyUp => (1.76, 174.0),
                ClipId::Sploot | ClipId::Sleep => (base_scale, 176.0),
                ClipId::Meow => (1.60, 212.0),
                _ => (base_scale, 188.0),
            };
            renderer.render_at_spec(&mut cell, &pose, spec, cw as f32 * 0.5, oy, scale, false, None);
            sheet.draw_pixmap((ci as u32 * cw) as i32, y0, cell.as_ref(), &paint, Transform::identity(), None);
        }
    }

    sheet.save_png(out_path).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load_preset_files() -> Vec<std::path::PathBuf> {
        let mut out: Vec<_> = std::fs::read_dir("presets")
            .expect("presets directory exists")
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json"))
            .collect();
        out.sort();
        out
    }

    #[test]
    fn all_preset_specs_validate_and_render_both_styles() {
        let files = load_preset_files();
        assert!(files.len() >= 8, "expected >= 8 presets, got {}", files.len());
        let mut renderer = RigRenderer::new();
        let mut pm = Pixmap::new(240, 240).unwrap();
        for p in files {
            let spec = PetSpec::load_from_file(&p)
                .unwrap_or_else(|e| panic!("failed to load {}: {e}", p.display()));
            let pet = spec.runtime_pet_id();
            for style in [RenderStyle::Soft3d, RenderStyle::LineArt] {
                renderer.set_style(style);
                let clips: &[ClipId] = if spec.species.is_dog() {
                    &[ClipId::Idle, ClipId::Walk, ClipId::Sit, ClipId::Sploot, ClipId::Sleep, ClipId::BellyUp]
                } else {
                    &[ClipId::Idle, ClipId::Walk, ClipId::Sit, ClipId::Stretch, ClipId::Sleep, ClipId::Meow]
                };
                for &clip in clips {
                    let mut pose = crate::pose::sample_clip_for(pet, clip, 0.25, -35.0 * DEG);
                    pose.root.yaw += -35.0 * DEG;
                    renderer.render_frame_spec(&mut pm, &pose, &spec, 120.0, 178.0, 2.0, false, None);
                    let opaque = pm.data().chunks_exact(4).filter(|px| px[3] > 200).count();
                    assert!(
                        opaque > 800,
                        "{} {:?} {:?} rendered too few opaque pixels: {}",
                        spec.id,
                        style,
                        clip,
                        opaque
                    );
                    let lum_sum: u64 = pm
                        .data()
                        .chunks_exact(4)
                        .filter(|px| px[3] > 240)
                        .map(|px| px[0] as u64 + px[1] as u64 + px[2] as u64)
                        .sum();
                    let mean_lum = lum_sum as f32 / opaque.max(1) as f32 / 3.0;
                    assert!(
                        mean_lum > 35.0,
                        "{} {:?} {:?} mean luminance suspiciously dark (possible NaN shading): {:.1}",
                        spec.id,
                        style,
                        clip,
                        mean_lum
                    );
                }
            }
        }
    }

    #[test]
    fn modular_dog_and_cat_diagonal_walk_are_mirror_symmetric() {
        let mut renderer = RigRenderer::new();
        let mut pm_l = Pixmap::new(240, 240).unwrap();
        let mut pm_r = Pixmap::new(240, 240).unwrap();
        for path in [
            "presets/corgi.json",
            "presets/golden.json",
            "presets/shiba.json",
            "presets/ragdoll_cat.json",
            "presets/orange_tabby_cat.json",
        ] {
            let spec = PetSpec::load_from_file(Path::new(path)).unwrap();
            let pet = spec.runtime_pet_id();
            renderer.set_style(RenderStyle::LineArt);
            let mut pl = crate::pose::sample_clip_for(pet, ClipId::Walk, 0.25, -45.0 * DEG);
            pl.root.yaw += -45.0 * DEG;
            let mut pr = crate::pose::sample_clip_for(pet, ClipId::Walk, 0.75, 45.0 * DEG);
            pr.root.yaw += 45.0 * DEG;
            pr.head.yaw = -pl.head.yaw;
            pr.head.roll = -pl.head.roll;
            pr.tail.side = -pl.tail.side;
            pr.tail.curl_side = -pl.tail.curl_side;
            pr.pelvis.x = -pl.pelvis.x;
            renderer.render_frame_spec(&mut pm_l, &pl, &spec, 120.0, 178.0, 2.2, false, None);
            renderer.render_frame_spec(&mut pm_r, &pr, &spec, 120.0, 178.0, 2.2, false, None);
            let mut diff = 0usize;
            let mut union = 0usize;
            let dl = pm_l.data();
            let dr = pm_r.data();
            for y in 0..240usize {
                for x in 0..240usize {
                    let al = dl[(y * 240 + x) * 4 + 3] > 128;
                    let ar = dr[(y * 240 + (239 - x)) * 4 + 3] > 128;
                    if al || ar {
                        union += 1;
                        if al != ar {
                            diff += 1;
                        }
                    }
                }
            }
            let ratio = diff as f32 / union.max(1) as f32;
            assert!(
                ratio < 0.08,
                "{} mirror silhouette mismatch too large: {:.3}",
                spec.id,
                ratio
            );
        }
    }

    #[test]
    fn modular_belly_up_renders_opaque_all_yaws() {
        let spec = PetSpec::load_from_file(Path::new("presets/corgi.json")).unwrap();
        let pet = spec.runtime_pet_id();
        let mut renderer = RigRenderer::new();
        let mut pm = Pixmap::new(240, 240).unwrap();
        for yaw_deg in [-135.0f32, -45.0, 0.0, 45.0, 135.0] {
            for style in [RenderStyle::Soft3d, RenderStyle::LineArt] {
                renderer.set_style(style);
                let mut pose = crate::pose::sample_clip_for(pet, ClipId::BellyUp, 0.25, yaw_deg * DEG);
                pose.root.yaw += yaw_deg * DEG;
                renderer.render_frame_spec(&mut pm, &pose, &spec, 120.0, 176.0, 2.2, false, None);
                let opaque = pm.data().chunks_exact(4).filter(|px| px[3] > 240).count();
                assert!(opaque > 1500, "corgi belly_up {:?} yaw={} too sparse: {}", style, yaw_deg, opaque);
            }
        }
    }
}

