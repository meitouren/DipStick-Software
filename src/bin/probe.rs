//! Console probe for the SAA2: `probe COM31 [start_mhz stop_mhz points]`.
//! Prints device registers and one raw sweep, to check the USB link without the GUI.

#[allow(dead_code)]
#[path = "../vna.rs"]
mod vna;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let port = args.get(1).cloned().unwrap_or_else(|| "COM31".into());
    let start: f64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1.0) * 1e6;
    let stop: f64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(30.0) * 1e6;
    let points: u16 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(11);
    let (mut dev, info) = match vna::Saa2::open(&port) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("open failed: {e}");
            std::process::exit(1);
        }
    };
    println!("{info:?}");
    let step = if points > 1 {
        ((stop - start) / (points as f64 - 1.0)) as u64
    } else {
        0
    };
    for pass in 0..3 {
        let t = std::time::Instant::now();
        match dev.sweep(start as u64, step, points) {
            Ok(s) => {
                println!(
                    "sweep {pass}: {} points in {:?}",
                    s.freqs.len(),
                    t.elapsed()
                );
                if pass == 0 {
                    for i in 0..s.freqs.len() {
                        println!(
                            "  {:>12.0} Hz  S11raw {:+.5} {:+.5}j  |{:.4}|",
                            s.freqs[i],
                            s.s11[i].re,
                            s.s11[i].im,
                            s.s11[i].norm()
                        );
                    }
                }
            }
            Err(e) => {
                eprintln!("sweep {pass} failed: {e}");
                std::process::exit(2);
            }
        }
    }
}
