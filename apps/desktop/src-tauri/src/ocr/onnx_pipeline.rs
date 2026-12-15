use std::collections::VecDeque;

use image::{Rgb, RgbImage, RgbaImage, imageops::FilterType};

const DET_MEAN_BGR: [f32; 3] = [0.485, 0.456, 0.406];
const DET_STD_BGR: [f32; 3] = [0.229, 0.224, 0.225];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point2f {
    pub x: f32,
    pub y: f32,
}

impl Point2f {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    fn dist(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

pub type Quad = [Point2f; 4];

#[derive(Clone, Copy, Debug)]
pub struct DbNetParams {
    pub thresh: f32,
    pub box_thresh: f32,
    pub unclip_ratio: f32,
    pub min_size: f32,
    pub max_candidates: usize,
    pub limit_side_len: u32,
    pub border_pad: u32,
}

impl Default for DbNetParams {
    fn default() -> Self {
        Self {
            thresh: 0.3,
            box_thresh: 0.5,
            unclip_ratio: 1.6,
            min_size: 3.0,
            max_candidates: 1000,
            limit_side_len: 960,
            border_pad: 16,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DetInput {
    pub data: Vec<f32>,
    pub width: usize,
    pub height: usize,
    pub ratio_w: f32,
    pub ratio_h: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub orig_width: u32,
    pub orig_height: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DetectedBox {
    pub quad: Quad,
    pub score: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RecognizedBox {
    pub quad: Quad,
    pub text: String,
    pub score: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CtcCharset {
    tokens: Vec<String>,
}

impl CtcCharset {
    pub fn from_keys_str(content: &str) -> Self {
        let mut tokens = Vec::with_capacity(1024);
        // Index 0 is always the CTC blank token in PaddleOCR / RapidOCR.
        tokens.push(String::new());
        for line in content.lines() {
            tokens.push(line.to_string());
        }
        // PaddleOCR `use_space_char = True` appends a space token at the end.
        tokens.push(" ".to_string());
        Self { tokens }
    }

    pub fn from_metadata_str(content: &str) -> Self {
        Self::from_keys_str(content)
    }

    pub fn len(&self) -> usize {
        self.tokens.len()
    }

    pub fn get(&self, index: usize) -> Option<&str> {
        self.tokens.get(index).map(String::as_str)
    }
}

pub fn rgba_to_rgb_white_bg(image: &RgbaImage) -> RgbImage {
    let (width, height) = image.dimensions();
    let mut rgb = RgbImage::new(width, height);
    for (x, y, pixel) in image.enumerate_pixels() {
        let [r, g, b, a] = pixel.0;
        let alpha = u16::from(a);
        let inv = 255 - alpha;
        let out_r = ((u16::from(r) * alpha + 255 * inv) / 255) as u8;
        let out_g = ((u16::from(g) * alpha + 255 * inv) / 255) as u8;
        let out_b = ((u16::from(b) * alpha + 255 * inv) / 255) as u8;
        rgb.put_pixel(x, y, Rgb([out_r, out_g, out_b]));
    }
    rgb
}

fn edge_median_rgb(image: &RgbImage) -> Rgb<u8> {
    let (w, h) = image.dimensions();
    if w == 0 || h == 0 {
        return Rgb([255, 255, 255]);
    }
    let mut rs = Vec::new();
    let mut gs = Vec::new();
    let mut bs = Vec::new();
    let step_x = (w / 32).max(1);
    let step_y = (h / 32).max(1);
    for x in (0..w).step_by(step_x as usize) {
        for &y in &[0, h - 1] {
            let p = image.get_pixel(x, y).0;
            rs.push(p[0]);
            gs.push(p[1]);
            bs.push(p[2]);
        }
    }
    for y in (0..h).step_by(step_y as usize) {
        for &x in &[0, w - 1] {
            let p = image.get_pixel(x, y).0;
            rs.push(p[0]);
            gs.push(p[1]);
            bs.push(p[2]);
        }
    }
    rs.sort_unstable();
    gs.sort_unstable();
    bs.sort_unstable();
    let mid = rs.len() / 2;
    Rgb([rs[mid], gs[mid], bs[mid]])
}

fn pad_rgb_image(image: &RgbImage, pad: u32) -> RgbImage {
    if pad == 0 {
        return image.clone();
    }
    let fill = edge_median_rgb(image);
    let (w, h) = image.dimensions();
    let mut out = RgbImage::from_pixel(w + 2 * pad, h + 2 * pad, fill);
    for (x, y, px) in image.enumerate_pixels() {
        out.put_pixel(x + pad, y + pad, *px);
    }
    out
}

pub fn det_preprocess(image: &RgbImage, params: &DbNetParams) -> DetInput {
    let (orig_width, orig_height) = image.dimensions();
    let padded = pad_rgb_image(image, params.border_pad);
    let (pw, ph) = padded.dimensions();

    let max_side = pw.max(ph).max(1);
    let scale = if max_side > params.limit_side_len && params.limit_side_len > 0 {
        params.limit_side_len as f32 / max_side as f32
    } else {
        1.0
    };

    let resize_w = ((((pw as f32 * scale) / 32.0).round() as u32) * 32).max(32);
    let resize_h = ((((ph as f32 * scale) / 32.0).round() as u32) * 32).max(32);

    let resized = if resize_w == pw && resize_h == ph {
        padded
    } else {
        image::imageops::resize(&padded, resize_w, resize_h, FilterType::Triangle)
    };

    let w = resize_w as usize;
    let h = resize_h as usize;
    let plane = w * h;
    let mut data = vec![0.0_f32; 3 * plane];

    for (x, y, px) in resized.enumerate_pixels() {
        let [r, g, b] = px.0;
        let idx = y as usize * w + x as usize;
        data[idx] = (f32::from(b) / 255.0 - DET_MEAN_BGR[0]) / DET_STD_BGR[0];
        data[plane + idx] = (f32::from(g) / 255.0 - DET_MEAN_BGR[1]) / DET_STD_BGR[1];
        data[2 * plane + idx] = (f32::from(r) / 255.0 - DET_MEAN_BGR[2]) / DET_STD_BGR[2];
    }

    DetInput {
        data,
        width: w,
        height: h,
        ratio_w: resize_w as f32 / pw.max(1) as f32,
        ratio_h: resize_h as f32 / ph.max(1) as f32,
        pad_x: params.border_pad as f32,
        pad_y: params.border_pad as f32,
        orig_width,
        orig_height,
    }
}

#[derive(Clone, Copy, Debug)]
struct OrientedRect {
    center: Point2f,
    axis_u: Point2f,
    axis_v: Point2f,
    half_w: f32,
    half_h: f32,
}

impl OrientedRect {
    fn corners(&self) -> [Point2f; 4] {
        let du_x = self.axis_u.x * self.half_w;
        let du_y = self.axis_u.y * self.half_w;
        let dv_x = self.axis_v.x * self.half_h;
        let dv_y = self.axis_v.y * self.half_h;
        [
            Point2f::new(self.center.x - du_x - dv_x, self.center.y - du_y - dv_y),
            Point2f::new(self.center.x + du_x - dv_x, self.center.y + du_y - dv_y),
            Point2f::new(self.center.x + du_x + dv_x, self.center.y + du_y + dv_y),
            Point2f::new(self.center.x - du_x + dv_x, self.center.y - du_y + dv_y),
        ]
    }

    fn contains(&self, p: Point2f) -> bool {
        let dx = p.x - self.center.x;
        let dy = p.y - self.center.y;
        let pu = (dx * self.axis_u.x + dy * self.axis_u.y).abs();
        let pv = (dx * self.axis_v.x + dy * self.axis_v.y).abs();
        pu <= self.half_w + 1e-3 && pv <= self.half_h + 1e-3
    }
}

fn cross(o: Point2f, a: Point2f, b: Point2f) -> f32 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

fn convex_hull(mut pts: Vec<Point2f>) -> Vec<Point2f> {
    if pts.len() <= 2 {
        return pts;
    }
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
    pts.dedup_by(|a, b| (a.x - b.x).abs() < 1e-4 && (a.y - b.y).abs() < 1e-4);
    if pts.len() <= 2 {
        return pts;
    }

    let mut lower = Vec::with_capacity(pts.len());
    for &p in &pts {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper = Vec::with_capacity(pts.len());
    for &p in pts.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn min_area_rect(points: &[Point2f]) -> Option<OrientedRect> {
    if points.is_empty() {
        return None;
    }
    let hull = convex_hull(points.to_vec());
    if hull.is_empty() {
        return None;
    }
    if hull.len() == 1 {
        return Some(OrientedRect {
            center: hull[0],
            axis_u: Point2f::new(1.0, 0.0),
            axis_v: Point2f::new(0.0, 1.0),
            half_w: 0.5,
            half_h: 0.5,
        });
    }

    let mut best: Option<(f32, OrientedRect)> = None;
    let n = hull.len();
    for i in 0..n {
        let a = hull[i];
        let b = hull[(i + 1) % n];
        let edge_len = a.dist(b);
        if edge_len < 1e-5 {
            continue;
        }
        let ux = (b.x - a.x) / edge_len;
        let uy = (b.y - a.y) / edge_len;
        let vx = -uy;
        let vy = ux;

        let mut min_u = f32::INFINITY;
        let mut max_u = f32::NEG_INFINITY;
        let mut min_v = f32::INFINITY;
        let mut max_v = f32::NEG_INFINITY;
        for &p in &hull {
            let pu = p.x * ux + p.y * uy;
            let pv = p.x * vx + p.y * vy;
            min_u = min_u.min(pu);
            max_u = max_u.max(pu);
            min_v = min_v.min(pv);
            max_v = max_v.max(pv);
        }
        let w = (max_u - min_u) + 1.0;
        let h = (max_v - min_v) + 1.0;
        let area = w * h;
        if best.as_ref().is_none_or(|(best_area, _)| area < *best_area) {
            let cu = 0.5 * (min_u + max_u);
            let cv = 0.5 * (min_v + max_v);
            let center = Point2f::new(cu * ux + cv * vx, cu * uy + cv * vy);
            best = Some((
                area,
                OrientedRect {
                    center,
                    axis_u: Point2f::new(ux, uy),
                    axis_v: Point2f::new(vx, vy),
                    half_w: 0.5 * w,
                    half_h: 0.5 * h,
                },
            ));
        }
    }
    best.map(|(_, rect)| rect)
}

fn order_quad_clockwise(mut pts: [Point2f; 4]) -> Quad {
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
    let (tl, bl) = if pts[0].y <= pts[1].y {
        (pts[0], pts[1])
    } else {
        (pts[1], pts[0])
    };
    let (tr, br) = if pts[2].y <= pts[3].y {
        (pts[2], pts[3])
    } else {
        (pts[3], pts[2])
    };
    [tl, tr, br, bl]
}

fn obb_mean_score(prob_map: &[f32], map_w: usize, map_h: usize, obb: &OrientedRect) -> f32 {
    let corners = obb.corners();
    let min_x = corners
        .iter()
        .map(|p| p.x)
        .fold(f32::INFINITY, f32::min)
        .floor()
        .max(0.0) as usize;
    let max_x = corners
        .iter()
        .map(|p| p.x)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil()
        .min((map_w - 1) as f32) as usize;
    let min_y = corners
        .iter()
        .map(|p| p.y)
        .fold(f32::INFINITY, f32::min)
        .floor()
        .max(0.0) as usize;
    let max_y = corners
        .iter()
        .map(|p| p.y)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil()
        .min((map_h - 1) as f32) as usize;

    let mut sum = 0.0_f32;
    let mut count = 0u32;
    for y in min_y..=max_y {
        let row = y * map_w;
        for x in min_x..=max_x {
            if obb.contains(Point2f::new(x as f32, y as f32)) {
                sum += prob_map[row + x];
                count += 1;
            }
        }
    }
    if count == 0 { 0.0 } else { sum / count as f32 }
}

pub fn dbnet_extract_boxes(
    prob_map: &[f32],
    map_w: usize,
    map_h: usize,
    input: &DetInput,
    params: &DbNetParams,
) -> Vec<DetectedBox> {
    if map_w == 0 || map_h == 0 || prob_map.len() < map_w * map_h {
        return Vec::new();
    }

    let total = map_w * map_h;
    let mut bitmap = vec![0u8; total];
    for (dst, &p) in bitmap.iter_mut().zip(prob_map.iter().take(total)) {
        if p > params.thresh {
            *dst = 1;
        }
    }

    let mut visited = vec![false; total];
    let mut queue = VecDeque::new();
    let mut results = Vec::new();

    for start_y in 0..map_h {
        for start_x in 0..map_w {
            let start_idx = start_y * map_w + start_x;
            if bitmap[start_idx] == 0 || visited[start_idx] {
                continue;
            }
            if results.len() >= params.max_candidates {
                break;
            }

            visited[start_idx] = true;
            queue.clear();
            queue.push_back((start_x, start_y));
            let mut boundary = Vec::new();
            let mut pixel_count = 0usize;

            while let Some((x, y)) = queue.pop_front() {
                pixel_count += 1;
                let mut is_boundary = x == 0 || y == 0 || x + 1 == map_w || y + 1 == map_h;

                for dy in -1isize..=1 {
                    for dx in -1isize..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = x as isize + dx;
                        let ny = y as isize + dy;
                        if nx < 0 || ny < 0 || nx >= map_w as isize || ny >= map_h as isize {
                            continue;
                        }
                        let ux = nx as usize;
                        let uy = ny as usize;
                        let nidx = uy * map_w + ux;
                        if bitmap[nidx] == 0 {
                            if dx == 0 || dy == 0 {
                                is_boundary = true;
                            }
                        } else if !visited[nidx] {
                            visited[nidx] = true;
                            queue.push_back((ux, uy));
                        }
                    }
                }
                if is_boundary {
                    boundary.push(Point2f::new(x as f32, y as f32));
                }
            }

            if pixel_count < 4 || boundary.len() < 3 {
                continue;
            }

            let Some(obb) = min_area_rect(&boundary) else {
                continue;
            };
            let w = 2.0 * obb.half_w;
            let h = 2.0 * obb.half_h;
            if w.min(h) < 1.5 {
                continue;
            }

            let score = obb_mean_score(prob_map, map_w, map_h, &obb);
            if score < params.box_thresh {
                continue;
            }

            // DBNet Vatti unclip distance for an oriented rectangle:
            // distance = area * unclip_ratio / perimeter.
            let area = w * h;
            let perimeter = 2.0 * (w + h);
            let distance = (area * params.unclip_ratio) / perimeter.max(1e-5);
            let expanded = OrientedRect {
                half_w: obb.half_w + distance,
                half_h: obb.half_h + distance,
                ..obb
            };

            let raw_quad = order_quad_clockwise(expanded.corners());
            let max_orig_x = input.orig_width as f32;
            let max_orig_y = input.orig_height as f32;
            let mapped = raw_quad.map(|p| {
                let x = (p.x / input.ratio_w.max(1e-5) - input.pad_x).clamp(0.0, max_orig_x);
                let y = (p.y / input.ratio_h.max(1e-5) - input.pad_y).clamp(0.0, max_orig_y);
                Point2f::new(x, y)
            });

            let mapped_w = mapped[0].dist(mapped[1]).max(mapped[3].dist(mapped[2]));
            let mapped_h = mapped[0].dist(mapped[3]).max(mapped[1].dist(mapped[2]));
            if mapped_w < params.min_size || mapped_h < params.min_size {
                continue;
            }

            results.push(DetectedBox {
                quad: mapped,
                score,
            });
        }
    }

    results
}

fn solve_homography(dst: [Point2f; 4], src: [Point2f; 4]) -> Option<[f64; 9]> {
    let mut a = [[0.0_f64; 9]; 8];
    for i in 0..4 {
        let (x, y) = (f64::from(dst[i].x), f64::from(dst[i].y));
        let (u, v) = (f64::from(src[i].x), f64::from(src[i].y));
        a[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
        a[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
    }

    // Gaussian elimination with partial pivoting.
    for col in 0..8 {
        let mut pivot = col;
        let mut max_val = a[col][col].abs();
        for (row, r_vals) in a.iter().enumerate().skip(col + 1) {
            let val = r_vals[col].abs();
            if val > max_val {
                max_val = val;
                pivot = row;
            }
        }
        if max_val < 1e-12 {
            return None;
        }
        a.swap(col, pivot);

        let diag = a[col][col];
        for cell in a[col].iter_mut().skip(col) {
            *cell /= diag;
        }
        for row in 0..8 {
            if row == col {
                continue;
            }
            let factor = a[row][col];
            if factor.abs() < 1e-15 {
                continue;
            }
            let pivot_row = a[col];
            for c in col..9 {
                a[row][c] -= factor * pivot_row[c];
            }
        }
    }

    Some([
        a[0][8], a[1][8], a[2][8], a[3][8], a[4][8], a[5][8], a[6][8], a[7][8], 1.0,
    ])
}

fn sample_bilinear(image: &RgbImage, sx: f64, sy: f64) -> Rgb<u8> {
    let w = image.width() as i32;
    let h = image.height() as i32;
    let x = sx.clamp(0.0, f64::from(w - 1));
    let y = sy.clamp(0.0, f64::from(h - 1));
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let fx = x - f64::from(x0);
    let fy = y - f64::from(y0);

    let p00 = image.get_pixel(x0 as u32, y0 as u32).0;
    let p10 = image.get_pixel(x1 as u32, y0 as u32).0;
    let p01 = image.get_pixel(x0 as u32, y1 as u32).0;
    let p11 = image.get_pixel(x1 as u32, y1 as u32).0;

    let mut out = [0u8; 3];
    for c in 0..3 {
        let top = f64::from(p00[c]) * (1.0 - fx) + f64::from(p10[c]) * fx;
        let bot = f64::from(p01[c]) * (1.0 - fx) + f64::from(p11[c]) * fx;
        let val = top * (1.0 - fy) + bot * fy;
        out[c] = val.round().clamp(0.0, 255.0) as u8;
    }
    Rgb(out)
}

pub fn perspective_crop(image: &RgbImage, quad: &Quad) -> Option<RgbImage> {
    if image.width() == 0 || image.height() == 0 {
        return None;
    }
    let crop_w = quad[0].dist(quad[1]).max(quad[3].dist(quad[2])).round() as u32;
    let crop_h = quad[0].dist(quad[3]).max(quad[1].dist(quad[2])).round() as u32;
    if crop_w == 0 || crop_h == 0 {
        return None;
    }

    let dst = [
        Point2f::new(0.0, 0.0),
        Point2f::new(crop_w as f32, 0.0),
        Point2f::new(crop_w as f32, crop_h as f32),
        Point2f::new(0.0, crop_h as f32),
    ];
    let h = solve_homography(dst, *quad)?;

    let mut out = RgbImage::new(crop_w, crop_h);
    for dy in 0..crop_h {
        let yf = f64::from(dy) + 0.5;
        for dx in 0..crop_w {
            let xf = f64::from(dx) + 0.5;
            let denom = h[6] * xf + h[7] * yf + h[8];
            if denom.abs() < 1e-12 {
                continue;
            }
            let sx = (h[0] * xf + h[1] * yf + h[2]) / denom;
            let sy = (h[3] * xf + h[4] * yf + h[5]) / denom;
            out.put_pixel(dx, dy, sample_bilinear(image, sx, sy));
        }
    }

    // Standard PP-OCR rule: vertical text boxes (h/w >= 1.5) are rotated 90 deg CCW.
    if crop_h as f32 / crop_w as f32 >= 1.5 {
        Some(image::imageops::rotate270(&out))
    } else {
        Some(out)
    }
}

fn fill_normalized_bgr_padded(crop: &RgbImage, target_h: usize, target_w: usize, dst: &mut [f32]) {
    let (cw, ch) = crop.dimensions();
    let ratio = cw.max(1) as f32 / ch.max(1) as f32;
    let resized_w = ((target_h as f32 * ratio).ceil() as usize).clamp(1, target_w);
    let resized = image::imageops::resize(
        crop,
        resized_w as u32,
        target_h as u32,
        FilterType::Triangle,
    );

    let plane = target_h * target_w;
    for y in 0..target_h {
        for x in 0..resized_w {
            let [r, g, b] = resized.get_pixel(x as u32, y as u32).0;
            let idx = y * target_w + x;
            dst[idx] = (f32::from(b) / 255.0 - 0.5) / 0.5;
            dst[plane + idx] = (f32::from(g) / 255.0 - 0.5) / 0.5;
            dst[2 * plane + idx] = (f32::from(r) / 255.0 - 0.5) / 0.5;
        }
    }
}

pub fn cls_preprocess(crops: &[&RgbImage], target_h: usize, target_w: usize) -> Vec<f32> {
    let item_len = 3 * target_h * target_w;
    let mut batch = vec![0.0_f32; crops.len() * item_len];
    for (idx, crop) in crops.iter().enumerate() {
        let offset = idx * item_len;
        fill_normalized_bgr_padded(
            crop,
            target_h,
            target_w,
            &mut batch[offset..offset + item_len],
        );
    }
    batch
}

fn softmax_prob_at(row: &[f32], target_idx: usize) -> f32 {
    if row.is_empty() || target_idx >= row.len() {
        return 0.0;
    }
    let all_unit = row.iter().all(|v| (0.0..=1.0).contains(v));
    let sum: f32 = row.iter().copied().sum();
    if all_unit && (sum - 1.0).abs() <= 0.05 {
        return row[target_idx];
    }
    let max_v = row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut denom = 0.0_f32;
    for &v in row {
        denom += (v - max_v).exp();
    }
    if denom <= 0.0 {
        0.0
    } else {
        (row[target_idx] - max_v).exp() / denom
    }
}

pub fn cls_should_rotate_180(logits_or_probs: &[f32], thresh: f32) -> bool {
    if logits_or_probs.len() < 2 {
        return false;
    }
    let slice = &logits_or_probs[..2];
    let p0 = softmax_prob_at(slice, 0);
    let p1 = softmax_prob_at(slice, 1);
    p1 > p0 && p1 >= thresh
}

pub fn rec_preprocess_batch(
    crops: &[&RgbImage],
    rec_h: usize,
    min_rec_w: usize,
    max_rec_w: usize,
) -> (Vec<f32>, usize) {
    let mut max_ratio = min_rec_w as f32 / rec_h.max(1) as f32;
    for crop in crops {
        let (cw, ch) = crop.dimensions();
        let ratio = cw.max(1) as f32 / ch.max(1) as f32;
        max_ratio = max_ratio.max(ratio);
    }
    let batch_w = ((rec_h as f32 * max_ratio).ceil() as usize).clamp(min_rec_w, max_rec_w);
    let item_len = 3 * rec_h * batch_w;
    let mut batch = vec![0.0_f32; crops.len() * item_len];
    for (idx, crop) in crops.iter().enumerate() {
        let offset = idx * item_len;
        fill_normalized_bgr_padded(crop, rec_h, batch_w, &mut batch[offset..offset + item_len]);
    }
    (batch, batch_w)
}

pub fn ctc_greedy_decode(
    probs: &[f32],
    seq_len: usize,
    num_classes: usize,
    charset: &CtcCharset,
) -> (String, f32) {
    if seq_len == 0 || num_classes == 0 || probs.len() < seq_len * num_classes {
        return (String::new(), 0.0);
    }

    let mut out = String::new();
    let mut score_sum = 0.0_f32;
    let mut emitted = 0u32;
    let mut prev_idx = 0usize;

    for t in 0..seq_len {
        let row = &probs[t * num_classes..(t + 1) * num_classes];
        let mut best_idx = 0usize;
        let mut best_val = f32::NEG_INFINITY;
        for (c, &val) in row.iter().enumerate() {
            if val > best_val {
                best_val = val;
                best_idx = c;
            }
        }
        if best_idx != 0 && best_idx != prev_idx {
            if let Some(token) = charset.get(best_idx) {
                out.push_str(token);
                score_sum += softmax_prob_at(row, best_idx);
                emitted += 1;
            }
        }
        prev_idx = best_idx;
    }

    let avg_score = if emitted == 0 {
        0.0
    } else {
        score_sum / emitted as f32
    };
    (out, avg_score)
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x3000..=0x303F
            | 0xFF00..=0xFFEF
    )
}

fn quad_bounds(quad: &Quad) -> (f32, f32, f32, f32) {
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for p in quad {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    (min_x, max_x, min_y, max_y)
}

struct LineGroup<'a> {
    items: Vec<(&'a RecognizedBox, f32, f32, f32, f32)>,
    y_min: f32,
    y_max: f32,
    y_center_sum: f32,
    height_sum: f32,
}

impl<'a> LineGroup<'a> {
    fn avg_y_center(&self) -> f32 {
        self.y_center_sum / self.items.len() as f32
    }

    fn avg_height(&self) -> f32 {
        (self.height_sum / self.items.len() as f32).max(1.0)
    }
}

pub fn sort_and_join_boxes(boxes: &[RecognizedBox], min_score: f32) -> (String, Option<f32>) {
    let mut kept: Vec<(&RecognizedBox, f32, f32, f32, f32)> = boxes
        .iter()
        .filter(|b| b.score >= min_score && !b.text.trim().is_empty())
        .map(|b| {
            let (min_x, max_x, min_y, max_y) = quad_bounds(&b.quad);
            (b, min_x, max_x, min_y, max_y)
        })
        .collect();

    if kept.is_empty() {
        return (String::new(), None);
    }

    kept.sort_by(|a, b| {
        let ay = 0.5 * (a.3 + a.4);
        let by = 0.5 * (b.3 + b.4);
        ay.total_cmp(&by).then_with(|| a.1.total_cmp(&b.1))
    });

    let mut lines: Vec<LineGroup<'_>> = Vec::new();
    for item in kept {
        let (_, _, _, min_y, max_y) = item;
        let y_center = 0.5 * (min_y + max_y);
        let height = (max_y - min_y).max(1.0);

        let mut best_line: Option<(usize, f32)> = None;
        for (idx, line) in lines.iter().enumerate() {
            let overlap = (max_y.min(line.y_max) - min_y.max(line.y_min)).max(0.0);
            let min_h = height.min(line.avg_height());
            let center_diff = (y_center - line.avg_y_center()).abs();
            if overlap / min_h >= 0.4 || center_diff <= 0.5 * min_h {
                if best_line.is_none_or(|(_, best_diff)| center_diff < best_diff) {
                    best_line = Some((idx, center_diff));
                }
            }
        }

        if let Some((idx, _)) = best_line {
            let line = &mut lines[idx];
            line.y_min = line.y_min.min(min_y);
            line.y_max = line.y_max.max(max_y);
            line.y_center_sum += y_center;
            line.height_sum += height;
            line.items.push(item);
        } else {
            lines.push(LineGroup {
                items: vec![item],
                y_min: min_y,
                y_max: max_y,
                y_center_sum: y_center,
                height_sum: height,
            });
        }
    }

    lines.sort_by(|a, b| a.avg_y_center().total_cmp(&b.avg_y_center()));

    let mut rendered_lines = Vec::with_capacity(lines.len());
    let mut score_sum = 0.0_f32;
    let mut score_count = 0u32;

    for mut line in lines {
        line.items.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut line_text = String::new();
        for (b, _, _, _, _) in line.items {
            let piece = b.text.trim();
            if piece.is_empty() {
                continue;
            }
            if !line_text.is_empty() {
                let last_ch = line_text.chars().last();
                let first_ch = piece.chars().next();
                let adjacent_cjk = last_ch.is_some_and(is_cjk) && first_ch.is_some_and(is_cjk);
                let already_spaced = last_ch.is_some_and(char::is_whitespace)
                    || first_ch.is_some_and(char::is_whitespace);
                if !adjacent_cjk && !already_spaced {
                    line_text.push(' ');
                }
            }
            line_text.push_str(piece);
            score_sum += b.score;
            score_count += 1;
        }
        if !line_text.is_empty() {
            rendered_lines.push(line_text);
        }
    }

    let confidence = if score_count == 0 {
        None
    } else {
        Some(((score_sum / score_count as f32) * 100.0).clamp(0.0, 100.0))
    };
    (rendered_lines.join("\n"), confidence)
}

#[cfg(test)]
mod tests {
    use image::Rgb;

    use super::*;

    #[test]
    fn det_preprocess_resizes_to_multiple_of_32_and_normalizes_bgr() {
        let img = RgbImage::from_pixel(100, 50, Rgb([255, 128, 0]));
        let params = DbNetParams {
            border_pad: 0,
            limit_side_len: 960,
            ..DbNetParams::default()
        };
        let input = det_preprocess(&img, &params);
        assert_eq!(input.width % 32, 0);
        assert_eq!(input.height % 32, 0);
        assert!(input.width >= 32 && input.height >= 32);
        assert_eq!(input.data.len(), 3 * input.width * input.height);

        let plane = input.width * input.height;
        // BGR order: c0=B(0), c1=G(128), c2=R(255)
        let expected_b = (0.0 / 255.0 - 0.485) / 0.229;
        let expected_g = (128.0 / 255.0 - 0.456) / 0.224;
        let expected_r = (255.0 / 255.0 - 0.406) / 0.225;
        assert!((input.data[0] - expected_b).abs() < 1e-3);
        assert!((input.data[plane] - expected_g).abs() < 1e-3);
        assert!((input.data[2 * plane] - expected_r).abs() < 1e-3);
    }

    #[test]
    fn dbnet_extracts_unclipped_clockwise_boxes_and_filters_low_score_noise() {
        let map_w = 128usize;
        let map_h = 96usize;
        let mut prob = vec![0.0_f32; map_w * map_h];
        // Strong text region: x in 20..80, y in 20..36 (60x16)
        for y in 20..36 {
            for x in 20..80 {
                prob[y * map_w + x] = 0.92;
            }
        }
        // Weak noise region: x in 20..50, y in 60..72 with score 0.35 (above thresh 0.3, below box_thresh 0.5)
        for y in 60..72 {
            for x in 20..50 {
                prob[y * map_w + x] = 0.35;
            }
        }
        let input = DetInput {
            data: Vec::new(),
            width: map_w,
            height: map_h,
            ratio_w: 1.0,
            ratio_h: 1.0,
            pad_x: 0.0,
            pad_y: 0.0,
            orig_width: map_w as u32,
            orig_height: map_h as u32,
        };
        let params = DbNetParams {
            thresh: 0.3,
            box_thresh: 0.5,
            unclip_ratio: 1.6,
            min_size: 3.0,
            max_candidates: 100,
            limit_side_len: 960,
            border_pad: 0,
        };

        let boxes = dbnet_extract_boxes(&prob, map_w, map_h, &input, &params);
        assert_eq!(boxes.len(), 1);
        let q = boxes[0].quad;
        // Clockwise order [tl, tr, br, bl]
        assert!(q[0].x < q[1].x);
        assert!(q[3].x < q[2].x);
        assert!(q[0].y < q[3].y);
        assert!(q[1].y < q[2].y);
        // Unclipped box must expand beyond the core [20..80] x [20..36]
        assert!(q[0].x < 20.0);
        assert!(q[1].x > 79.0);
        assert!(q[0].y < 20.0);
        assert!(q[3].y > 35.0);
        assert!(boxes[0].score > 0.85);
    }

    #[test]
    fn perspective_crop_warps_quad_and_rotates_tall_vertical_crops() {
        let mut img = RgbImage::from_pixel(64, 64, Rgb([255, 255, 255]));
        // Draw a red horizontal bar at x in 10..40, y in 12..24
        for y in 12..24 {
            for x in 10..40 {
                img.put_pixel(x, y, Rgb([200, 10, 10]));
            }
        }
        let horiz_quad = [
            Point2f::new(10.0, 12.0),
            Point2f::new(40.0, 12.0),
            Point2f::new(40.0, 24.0),
            Point2f::new(10.0, 24.0),
        ];
        let crop = perspective_crop(&img, &horiz_quad).unwrap();
        assert_eq!(crop.dimensions(), (30, 12));
        let center = crop.get_pixel(15, 6);
        assert!(center[0] > 180 && center[1] < 30);

        // Tall vertical box (height / width >= 1.5) rotates 90 deg CCW -> width > height
        let vert_quad = [
            Point2f::new(10.0, 10.0),
            Point2f::new(20.0, 10.0),
            Point2f::new(20.0, 50.0),
            Point2f::new(10.0, 50.0),
        ];
        let vcrop = perspective_crop(&img, &vert_quad).unwrap();
        assert_eq!(vcrop.dimensions(), (40, 10));
    }

    #[test]
    fn cls_threshold_flips_only_confident_180_predictions() {
        assert!(cls_should_rotate_180(&[0.05, 0.95], 0.9));
        assert!(!cls_should_rotate_180(&[0.20, 0.80], 0.9));
        assert!(!cls_should_rotate_180(&[0.98, 0.02], 0.9));
    }

    #[test]
    fn ctc_greedy_decode_handles_french_accents_repeats_spaces_and_cjk() {
        let keys = "O\nù\ne\ns\nt\nl\nc\na\nf\né\n?\n’\nœ\nç\n你\n好\n";
        let charset = CtcCharset::from_keys_str(keys);
        // Index 0 = blank, 1..=16 = keys, 17 = space
        assert_eq!(charset.get(0), Some(""));
        assert_eq!(charset.get(2), Some("ù"));
        assert_eq!(charset.get(10), Some("é"));
        assert_eq!(charset.get(12), Some("’"));
        assert_eq!(charset.get(13), Some("œ"));
        assert_eq!(charset.get(14), Some("ç"));
        assert_eq!(charset.get(17), Some(" "));

        let num_classes = charset.len();
        // Encode "Où est ll’œéç?" with duplicates and blank-separated repeat:
        let seq = [
            1usize, 2, 2, 0, 17, 3, 4, 5, 17, 6, 0, 6, 12, 13, 10, 14, 11,
        ];
        let mut probs = vec![0.001_f32; seq.len() * num_classes];
        for (t, &cls) in seq.iter().enumerate() {
            probs[t * num_classes + cls] = 0.95;
        }
        let (decoded, score) = ctc_greedy_decode(&probs, seq.len(), num_classes, &charset);
        assert_eq!(decoded, "Où est ll’œéç?");
        assert!((score - 0.95).abs() < 0.01);

        // CJK decode: 你(15), blank(0), 好(16) with normalized probability rows
        let cjk_seq = [15usize, 15, 0, 16];
        let rest_prob = (1.0 - 0.90) / (num_classes - 1) as f32;
        let mut cjk_probs = vec![rest_prob; cjk_seq.len() * num_classes];
        for (t, &cls) in cjk_seq.iter().enumerate() {
            cjk_probs[t * num_classes + cls] = 0.90;
        }
        let (cjk_text, cjk_score) =
            ctc_greedy_decode(&cjk_probs, cjk_seq.len(), num_classes, &charset);
        assert_eq!(cjk_text, "你好");
        assert!((cjk_score - 0.90).abs() < 0.01);

        // Raw logits (outside [0, 1]) are softmax-normalized automatically
        let mut raw_logits = vec![-5.0_f32; 2 * num_classes];
        raw_logits[1] = 8.0; // 'O'
        raw_logits[num_classes + 2] = 8.0; // 'ù'
        let (logit_text, logit_score) = ctc_greedy_decode(&raw_logits, 2, num_classes, &charset);
        assert_eq!(logit_text, "Où");
        assert!(logit_score > 0.99);
    }

    #[test]
    fn reading_order_sorts_lines_top_to_bottom_and_left_to_right_preserving_line_breaks() {
        let mk_quad = |x: f32, y: f32, w: f32, h: f32| {
            [
                Point2f::new(x, y),
                Point2f::new(x + w, y),
                Point2f::new(x + w, y + h),
                Point2f::new(x, y + h),
            ]
        };
        let boxes = vec![
            // Line 2 right
            RecognizedBox {
                quad: mk_quad(120.0, 62.0, 90.0, 20.0),
                text: "à Paris.".into(),
                score: 0.92,
            },
            // Line 1 right (slightly jittered y)
            RecognizedBox {
                quad: mk_quad(110.0, 12.0, 100.0, 20.0),
                text: "le café ?".into(),
                score: 0.96,
            },
            // Line 2 left
            RecognizedBox {
                quad: mk_quad(10.0, 60.0, 95.0, 20.0),
                text: "C’est l’été".into(),
                score: 0.94,
            },
            // Line 1 left
            RecognizedBox {
                quad: mk_quad(10.0, 10.0, 85.0, 20.0),
                text: "Où est".into(),
                score: 0.98,
            },
            // Noise box below min_score
            RecognizedBox {
                quad: mk_quad(10.0, 110.0, 30.0, 10.0),
                text: "noise".into(),
                score: 0.10,
            },
        ];

        let (text, confidence) = sort_and_join_boxes(&boxes, 0.3);
        assert_eq!(text, "Où est le café ?\nC’est l’été à Paris.");
        let conf = confidence.unwrap();
        assert!((conf - 95.0).abs() < 0.5);
    }

    #[test]
    fn reading_order_joins_adjacent_cjk_without_spurious_spaces() {
        let mk_quad = |x: f32, y: f32, w: f32, h: f32| {
            [
                Point2f::new(x, y),
                Point2f::new(x + w, y),
                Point2f::new(x + w, y + h),
                Point2f::new(x, y + h),
            ]
        };
        let boxes = vec![
            RecognizedBox {
                quad: mk_quad(90.0, 10.0, 60.0, 24.0),
                text: "世界".into(),
                score: 0.95,
            },
            RecognizedBox {
                quad: mk_quad(10.0, 10.0, 60.0, 24.0),
                text: "你好".into(),
                score: 0.95,
            },
        ];
        let (text, _) = sort_and_join_boxes(&boxes, 0.3);
        assert_eq!(text, "你好世界");
    }
}
