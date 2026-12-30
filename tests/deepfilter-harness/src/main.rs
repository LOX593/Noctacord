const FRAME_SAMPLES: usize = 960;
fn boost_thread() {}
#[allow(dead_code)]
#[path = "../../../src/voice/audio/noise.rs"]
mod noise;

fn main() {
    let init = std::time::Instant::now();
    let mut model = noise::DeepModel::new().unwrap();
    let init_ms = init.elapsed().as_secs_f64() * 1000.0;
    let args: Vec<_> = std::env::args().collect();
    let input = args.get(1).map(|p| std::fs::read(p).unwrap());
    let mut samples: Vec<f32> = input.map(|bytes| bytes.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect())
        .unwrap_or_else(|| (0..480_000).map(|i| ((i as f32 * 0.03).sin() * 0.04) + (i as f32 * 0.087).sin() * 0.02).collect());
    let mut times = Vec::new();
    for chunk in samples.chunks_exact_mut(FRAME_SAMPLES) {
        let mut frame: [f32; FRAME_SAMPLES] = chunk.try_into().unwrap();
        let start = std::time::Instant::now();
        model.process(&mut frame).unwrap();
        times.push(start.elapsed().as_secs_f64() * 1000.0);
        chunk.copy_from_slice(&frame);
    }
    let mean = times.iter().sum::<f64>() / times.len() as f64;
    times.sort_by(f64::total_cmp);
    if let Some(path) = args.get(2) { std::fs::write(path, samples.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap(); }
    println!("{}", serde_json::json!({"init_ms":init_ms,"frame_ms":20,"mean_process_ms":mean,"p99_process_ms":times[times.len()*99/100],"max_process_ms":times.last(),"frames":times.len()}));
}
