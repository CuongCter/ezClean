// Vẽ icon ezClean bằng code (dùng chung cho build.rs và cửa sổ app).
// Hình tròn xanh ngọc có tia lấp lánh trắng, khử răng cưa bằng siêu lấy mẫu 4x4.
// Lưu ý: file này được include! vào build.rs nên không dùng doc comment `//!`.

pub fn icon_rgba(s: usize) -> Vec<u8> {
    const SS: usize = 4;
    let mut rgba = vec![0u8; s * s * 4];
    let k = s as f32 / 64.0;
    let c = s as f32 / 2.0;
    let r = 30.5 * k;
    for y in 0..s {
        for x in 0..s {
            let (mut pr, mut pg, mut pb, mut pa) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let fx = x as f32 + (sx as f32 + 0.5) / SS as f32;
                    let fy = y as f32 + (sy as f32 + 0.5) / SS as f32;
                    let dx = fx - c;
                    let dy = fy - c;
                    if dx * dx + dy * dy > r * r {
                        continue;
                    }
                    let t = fy / s as f32;
                    let (mut cr, mut cg, mut cb) = (18.0 + 22.0 * t, 182.0 - 52.0 * t, 142.0 - 30.0 * t);
                    // Ngôi sao 4 cánh ở giữa + ngôi sao nhỏ góc trên phải.
                    let (ax, ay) = (dx.abs() / k, dy.abs() / k);
                    let (bx, by) = ((dx / k - 11.0).abs(), (dy / k + 11.0).abs());
                    if (ax * ay < 18.0 && ax + ay < 22.0) || (bx * by < 3.0 && bx + by < 7.0) {
                        cr = 255.0;
                        cg = 255.0;
                        cb = 255.0;
                    }
                    pr += cr;
                    pg += cg;
                    pb += cb;
                    pa += 1.0;
                }
            }
            if pa > 0.0 {
                let i = (y * s + x) * 4;
                let n = (SS * SS) as f32;
                rgba[i] = (pr / pa) as u8;
                rgba[i + 1] = (pg / pa) as u8;
                rgba[i + 2] = (pb / pa) as u8;
                rgba[i + 3] = (pa / n * 255.0) as u8;
            }
        }
    }
    rgba
}
