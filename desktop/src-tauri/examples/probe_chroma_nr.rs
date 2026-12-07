// Chroma-NR A/B probe: decodes a RAW with native NR OFF, then runs the Fast-tier passes
// (shadow + full-res chroma wavelet) and the interactive half-res chroma pass separately,
// timing the chroma pass (median of N=3) and writing each result as an sRGB PNG for ΔE /
// crop comparison against another build.
//   cargo run --release --example probe_chroma_nr -- in.RW2 out_prefix
#[path = "../src/trash_undo.rs"]
mod trash_undo;
#[path = "../src/platform/mod.rs"]
mod platform;
#[path = "../src/diag.rs"]
mod diag;
#[path = "../src/lens_correct.rs"]
mod lens_correct;
#[path = "../src/sam.rs"]
mod sam;
#[path = "../src/rawdenoise.rs"]
mod rawdenoise;
#[path = "../src/raw_decode.rs"]
mod raw_decode;

fn save(path: &str, rgb16: &[u16], w: u32, h: u32, m: rawdenoise::Mat3) {
    let rgba = raw_decode::srgb_rgba(rgb16, m);
    image::RgbaImage::from_raw(w, h, rgba).unwrap().save(path).unwrap();
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (inp, pre) = (&a[1], &a[2]);
    let bytes = std::fs::read(inp).unwrap();
    let d = raw_decode::decode_rw2_bytes(&bytes, true, raw_decode::NrTier::Off, "", false, None).unwrap();
    let (w, h) = (d.width as usize, d.height as usize);
    let mut times = Vec::new();
    let mut full = Vec::new();
    for _ in 0..3 {
        let mut x = d.rgb16.clone();
        raw_decode::denoise_shadows_rgb16(&mut x, w, h);
        let t = std::time::Instant::now();
        raw_decode::denoise_chroma_wavelet_rgb16(&mut x, w, h, d.iso);
        times.push(t.elapsed().as_secs_f64());
        full = x;
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut half = d.rgb16.clone();
    let t = std::time::Instant::now();
    raw_decode::denoise_chroma_half(&mut half, w, h, d.iso);
    let th = t.elapsed().as_secs_f64();
    println!("TIMING {} iso={} full_chroma_median={:.3}s half_chroma={:.3}s", inp, d.iso, times[1], th);
    save(&format!("{pre}_fast.png"), &full, d.width, d.height, d.xyz_to_cam);
    save(&format!("{pre}_half.png"), &half, d.width, d.height, d.xyz_to_cam);
    save(&format!("{pre}_off.png"), &d.rgb16, d.width, d.height, d.xyz_to_cam);
}
